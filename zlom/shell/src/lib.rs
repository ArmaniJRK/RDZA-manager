pub mod parser {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Command {
        pub program: String,
        pub arguments: Vec<String>,
    }

    pub fn parse(input: &str) -> Result<Command, &'static str> {
        let mut parts = input.split_whitespace();

        let program = parts.next().ok_or("Puste polecenie")?;

        Ok(Command {
            program: program.to_string(),
            arguments: parts.map(str::to_string).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::parser::*;

    #[test]
    fn parses_simple_command() {
        let command = parse("echo hello").unwrap();

        assert_eq!(command.program, "echo");
        assert_eq!(command.arguments, vec!["hello"]);
    }

    #[test]
    fn rejects_empty_command() {
        assert!(parse("").is_err());
    }
}
