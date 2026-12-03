//! YAML is read as a stream of events and never built into a tree: a small file can use
//! references to describe a tree too large for any computer.
use yaml_rust2::{parser::Parser, Event};

const DEPTH: usize = 100;

/// Calls `seen` with each event and how many lists and maps enclose it.
pub fn walk(text: &str, mut seen: impl FnMut(&Event, usize)) -> Result<(), String> {
    let mut parser = Parser::new_from_str(text);
    let mut depth = 0usize;
    loop {
        let (event, _) = parser.next_token().map_err(|e| e.to_string())?;
        if matches!(event, Event::MappingEnd | Event::SequenceEnd) {
            depth = depth.saturating_sub(1);
        }
        seen(&event, depth);
        match event {
            Event::MappingStart(..) | Event::SequenceStart(..) => depth += 1,
            Event::StreamEnd => return Ok(()),
            _ => {}
        }
        if depth > DEPTH {
            return Err("it is nested too deeply".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::walk;

    #[test]
    fn references_and_deep_nesting_cost_nothing() {
        let mut bomb = String::from("a0: &a0 [x,x,x,x,x,x,x,x,x,x]\n");
        for i in 1..12 {
            let refs = vec![format!("*a{}", i - 1); 10].join(",");
            bomb.push_str(&format!("a{i}: &a{i} [{refs}]\n"));
        }
        assert!(walk(&bomb, |_, _| {}).is_ok());
        assert!(walk(&"[".repeat(100_000), |_, _| {}).is_err());
    }
}
