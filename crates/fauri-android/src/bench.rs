//! `fauri android bench`: the GPU frame cost of the installed app on a connected Quest with
//! nobody wearing it, per stage of the app's own bench.
//!
//! Holds the proximity sensor "on face" so the app keeps rendering, starts it with the given
//! debug flags (`benchpose` always: the view looks at the stage from where a player stands),
//! records the log and prints per-stage numbers. The headset should lie facing a lit room:
//! tracking lost in the dark hides the app behind a system dialog.

use std::fs::File;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use crate::push::Adb;

pub struct Bench {
    pub app_id: String,
    pub flags_property: String,
    pub flags: String,
    pub seconds: u64,
    pub device: Option<String>,
}

/// Records the log into `log` and prints the table.
pub fn bench(bench: &Bench, log: &Path) -> Result<(), String> {
    let adb = Adb::new(bench.device.clone())?;
    adb.ready()?;
    let flags = format!("benchpose,{}", bench.flags);
    if flags.len() > 91 {
        return Err(format!("flags longer than an Android property allows (91): {flags}"));
    }
    let _ = adb.text(&["shell", "am", "broadcast", "-a", "com.oculus.vrpowermanager.prox_close"]);
    adb.run(&["shell", "input", "keyevent", "KEYCODE_WAKEUP"])?;
    adb.run(&["shell", "setprop", &bench.flags_property, &flags])?;
    adb.run(&["shell", "am", "force-stop", &bench.app_id])?;
    adb.run(&["logcat", "-c"])?;
    std::fs::create_dir_all(log.parent().unwrap_or(Path::new("."))).map_err(|error| error.to_string())?;
    // Streamed and filtered: system chatter would push these lines out of the ring buffer.
    let file = File::create(log).map_err(|error| error.to_string())?;
    let mut logcat = adb.command().args(["logcat", "VrApi:I", "RustStdoutStderr:I", "*:S"]).stdout(file).stderr(Stdio::null()).spawn().map_err(|error| error.to_string())?;
    let _ = adb.text(&["shell", "am", "start", "-n", &format!("{}/android.app.NativeActivity", bench.app_id)]);
    std::thread::sleep(Duration::from_secs(bench.seconds));
    let _ = logcat.kill();
    let _ = logcat.wait();
    let _ = adb.run(&["shell", "setprop", &bench.flags_property, "\"\""]);
    let _ = adb.run(&["shell", "am", "force-stop", &bench.app_id]);
    let _ = adb.text(&["shell", "am", "broadcast", "-a", "com.oculus.vrpowermanager.automation_disable"]);
    let text = std::fs::read(log).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).map_err(|error| error.to_string())?;
    print!("{}", table(&text));
    println!("log: {}", log.display());
    Ok(())
}

/// The first seconds of each stage (pipeline compiles, settling clocks) are left out.
const SKIP_SECONDS: usize = 3;

/// The number right after `key`.
fn after(line: &str, key: &str) -> Option<f64> {
    let rest = &line[line.find(key)? + key.len()..];
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// `,<n>/<MHz>MHz`: the GPU clock.
fn mhz(line: &str) -> Option<f64> {
    line.match_indices("MHz").find_map(|(at, _)| {
        let (head, number) = line[..at].rsplit_once('/')?;
        let digits = head.rsplit_once(',')?.1;
        (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())).then(|| number.parse().ok()).flatten()
    })
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    match values.len() {
        0 => f64::NAN,
        n if n % 2 == 1 => values[middle],
        _ => (values[middle - 1] + values[middle]) / 2.0,
    }
}

/// Per stage: the compositor's once-a-second `VrApi` lines between the app's
/// `bench: stage <n> <name>` markers. App GPU is one frame of the app (both eyes); 72 Hz
/// leaves 13.9 ms.
pub fn table(log: &str) -> String {
    let (mut stage, mut since, mut rows) = ("start".to_owned(), 0, Vec::<(String, [Option<f64>; 6])>::new());
    for line in log.lines() {
        if let Some(rest) = line.find("bench: stage ").map(|at| &line[at + 13..]) {
            let mut words = rest.split_whitespace();
            if let (Some(number), Some(name)) = (words.next().filter(|word| word.chars().all(|c| c.is_ascii_digit())), words.next()) {
                (stage, since) = (format!("{number} {name}"), 0);
                continue;
            }
        }
        if !line.contains("VrApi") || !line.contains("FPS=") {
            continue;
        }
        since += 1;
        let level = line.find("CPU4/GPU=").and_then(|at| after(line[at + 9..].split_once('/')?.1, ""));
        let values = [after(line, "FPS="), after(line, "Stale="), after(line, "App="), after(line, "GPU%="), level, mhz(line)];
        if since > SKIP_SECONDS && values[2].is_some_and(|gpu| gpu != 0.0) {
            rows.push((stage.clone(), values));
        }
    }
    let mut text = format!("{:18}{:>4}{:>7}{:>7}{:>9}{:>9}{:>7}{:>5}{:>6}\n", "stage", "s", "fps", "stale", "GPU ms", "GPU max", "busy%", "lvl", "MHz");
    let mut names: Vec<&String> = Vec::new();
    for (name, _) in &rows {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    for name in names {
        let group: Vec<&[Option<f64>; 6]> = rows.iter().filter(|(stage, _)| stage == name).map(|(_, values)| values).collect();
        let med = |key: usize| median(group.iter().filter_map(|values| values[key]).collect());
        let max = group.iter().filter_map(|values| values[2]).fold(f64::MIN, f64::max);
        text += &format!("{name:18}{:4}{:7.1}{:7.1}{:9.2}{max:9.2}{:7.0}{:5.0}{:6.0}\n", group.len(), med(0), med(1), med(2), med(3) * 100.0, med(4), med(5));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::table;

    #[test]
    fn stages_are_summed_up_from_the_log() {
        let vrapi = |gpu: &str| format!("I VrApi: FPS=72/72,Prd=40ms,Tear=0,Early=0,Stale=1,Stale2/5/10/max=0/0/0/0,VSnc=1,Lat=0,Fov=0,CPU4/GPU=4/3,1478/490MHz,OC=FF,TA=0/0/0,SP=N/N/N,Mem=1353MHz,Free=3093MB,PLS=0,Temp=32.0C/0.0C,TW=2.08ms,App={gpu}ms,GD=0.00ms,CPU&GPU=8.79ms,LCnt=1,GPU%=0.62,CPU%=0.21(W0.25),DSF=1.00,CFL=15.95/19.30\n");
        let mut log = String::from("I RustStdoutStderr: bench: stage 1 default\n");
        for gpu in ["9.00", "9.00", "9.00", "6.00", "8.00", "7.00"] {
            log += &vrapi(gpu);
        }
        let text = table(&log);
        let row = text.lines().nth(1).unwrap();
        assert_eq!(row, format!("{:18}{:4}{:7.1}{:7.1}{:9.2}{:9.2}{:7.0}{:5.0}{:6.0}", "1 default", 3, 72.0, 1.0, 7.0, 8.0, 62.0, 3.0, 490.0));
    }
}
