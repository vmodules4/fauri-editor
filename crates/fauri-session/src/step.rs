//! How far a job is: what it does now and, when it can be known, the part of the whole that is
//! done. A job with stages gives each its share of the bar ([`within`]), so the bar goes from
//! its start to its end once.

/// A step of a job, said as it goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub text: String,
    /// 0 to 1; none when it is not known.
    pub part: Option<f32>,
}

impl Step {
    pub fn new(text: impl Into<String>, part: f32) -> Self {
        Self { text: text.into(), part: Some(part.clamp(0.0, 1.0)) }
    }

    /// A step nobody knows the length of.
    pub fn unknown(text: impl Into<String>) -> Self {
        Self { text: text.into(), part: None }
    }
}

/// Who hears the steps.
pub type Say<'a> = &'a mut dyn FnMut(Step);

/// Says a stage's steps as a share of the whole: its 0 to 1 is `from` to `to` there. A step of
/// unknown length stays at the stage's start.
pub fn within<'a>(say: Say<'a>, from: f32, to: f32) -> impl FnMut(Step) + 'a {
    move |step| say(Step::new(step.text, from + (to - from) * step.part.unwrap_or(0.0)))
}

/// `done` of `of` megabytes, as words.
pub fn megabytes(done: u64, of: u64) -> String {
    let mb = |bytes: u64| bytes.div_ceil(1024 * 1024);
    format!("{} of {} MB", mb(done.min(of)), mb(of))
}

/// Steps as lines of a terminal: each new thing once, a long one again every tenth of the way.
pub fn print() -> impl FnMut(Step) {
    let (mut last, mut tenth) = (String::new(), 0);
    move |step| {
        // "Compiling 12 of 430" and "Compiling 13 of 430" are one thing.
        let what: String = step.text.chars().filter(|c| !c.is_ascii_digit()).collect();
        let now = step.part.map_or(0, |part| (part * 10.0) as u32);
        if what != last && step.part.is_none() || now != tenth || last.is_empty() {
            println!("{}{}", step.part.map_or_else(String::new, |part| format!("{:>3}%  ", (part * 100.0) as u32)), step.text);
        }
        (last, tenth) = (what, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stage_takes_its_share() {
        let mut heard = Vec::new();
        let mut say = |step: Step| heard.push(step.part.unwrap());
        {
            let mut stage = within(&mut say, 0.5, 0.75);
            stage(Step::unknown("start"));
            stage(Step::new("half", 0.5));
            stage(Step::new("end", 1.0));
        }
        assert_eq!(heard, [0.5, 0.625, 0.75]);
    }

    #[test]
    fn megabytes_are_read_at_a_glance() {
        assert_eq!(megabytes(3 * 1024 * 1024, 10 * 1024 * 1024), "3 of 10 MB");
        assert_eq!(megabytes(99, 5), "1 of 1 MB");
    }
}
