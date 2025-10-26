pub fn extract_arguments(input: &str) -> Vec<String> {
    let start = input.find('(').unwrap() + 1;
    let end = input.rfind(')').unwrap();
    let args_str = &input[start..end];
    args_str.split(',').map(|s| s.trim().to_string()).collect()
}

#[derive(Debug, Clone)]
pub struct AssignmentCall {
    pub left: String,
    pub right: Call,
}

pub fn extract_assignment_call(input: &str) -> AssignmentCall {
    let parts: Vec<&str> = input.splitn(2, '=').collect();
    let left = parts[0].trim().to_string();
    let right_str = parts[1].trim();
    let right = extract_call(right_str);
    AssignmentCall { left, right }
}

pub enum AssignmentValue {
    Call(Call),
    Other(String),
}

#[derive(Debug, Clone)]
pub struct Call {
    pub caller_components: Vec<String>,
    pub arguments: Vec<String>,
}

pub fn extract_call(input: &str) -> Call {
    let mut caller_components = Vec::new();
    let mut arguments = Vec::new();
    let mut parens_context = 0;

    let mut buf: String = String::new();
    for char in input.chars() {
        // if char.is_whitespace() {
        //     continue;
        // }

        if char == '.' {
            if parens_context == 0 {
                caller_components.push(buf.trim().to_owned());
                buf = String::new();
                continue;
            }
        }

        if char == '(' {
            parens_context += 1;
            if parens_context == 1 {
                caller_components.push(buf.trim().to_owned());
                buf = String::new();
                continue;
            }
        }

        if char == ')' {
            parens_context -= 1;
            if parens_context == 0 {
                arguments.push(buf.trim().to_owned());
                buf = String::new();
                continue;
            }
        }

        if char == ',' {
            if parens_context == 1 {
                arguments.push(buf.trim().to_owned());
                buf = String::new();
                continue;
            }
        }

        if char == ';' && parens_context == 0 {
            break;
        }

        if char.is_whitespace() && buf.is_empty() {
            continue;
        } else {
            buf.push(char);
        }
    }

    return Call {
        caller_components,
        arguments,
    };
}

#[derive(Debug, Clone)]
pub enum Statement {
    Call(Call),
    Assignment(String),
    Control(String), // if, for, while, etc.
    Other(String),
}

#[derive(Debug, Clone)]
struct StatementsParser {
    statements: Vec<Statement>,
    parens_context: usize,
    brace_context: usize,
    buf: String,
}

impl StatementsParser {
    pub fn new() -> Self {
        StatementsParser {
            statements: Vec::new(),
            parens_context: 0,
            brace_context: 0,
            buf: String::new(),
        }
    }

    pub fn parse(&mut self, input: &str) {
        for char in input.chars() {
            if char == '{' {
                self.brace_context += 1;
            } else if char == '}' {
                if self.brace_context == 0 {
                    self.push_statement_from_buf();
                    continue;
                }
                self.brace_context -= 1;
                if self.brace_context == 0 && self.parens_context == 0 {
                    self.buf.push(char);
                    self.push_statement_from_buf();
                    continue;
                }
            } else if char == '(' {
                self.parens_context += 1;
            } else if char == ')' {
                self.parens_context -= 1;
            }

            if char == ';' && self.parens_context == 0 && self.brace_context == 0 {
                self.push_statement_from_buf();

                continue;
            }

            self.buf.push(char);
        }

        if !self.buf.trim().is_empty() {
            self.push_statement_from_buf();
        }
    }

    pub fn push_statement_from_buf(&mut self) {
        let statement_str = self.buf.trim();
        if statement_str.starts_with("if ")
            || statement_str.starts_with("for ")
            || statement_str.starts_with("while ")
        {
            self.statements
                .push(Statement::Control(statement_str.to_string()));
        } else if statement_str.contains('=') {
            self.statements
                .push(Statement::Assignment(statement_str.to_string()));
        } else if statement_str.contains('(') {
            println!("Extracting call from statement: {}", statement_str);
            let call = extract_call(statement_str);
            self.statements.push(Statement::Call(call));
        } else {
            self.statements
                .push(Statement::Other(statement_str.to_string()));
        }
        self.buf = String::new();
    }
}

pub fn extract_statements(input: &str) -> Vec<Statement> {
    let mut parser = StatementsParser::new();
    parser.parse(input);
    parser.statements
}

pub fn extract_parens_content(input: &str) -> (&str, usize, usize) {
    return extract_container_content('(', ')', input);
}

pub fn extract_block_content(input: &str) -> (&str, usize, usize) {
    return extract_container_content('{', '}', input);
}

pub fn extract_container_content(open: char, close: char, input: &str) -> (&str, usize, usize) {
    let mut context = 0;

    let mut start_index = 0;
    let mut end_index = 0;

    let mut real_index = 0;
    for char in input.chars() {
        if char == open {
            context += 1;
            if context == 1 {
                start_index = real_index;
            }
        } else if char == close {
            context -= 1;
            if context == 0 {
                end_index = real_index;
                break;
            }
        }

        real_index += char.len_utf8();
    }

    (&input[start_index + 1..end_index], start_index, end_index)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct CallTestCase {
        input: &'static str,
        expected_caller: Vec<&'static str>,
        expected_arguments: Vec<&'static str>,
    }

    #[test]
    fn test_extract_call() {
        let test_cases = vec![
            CallTestCase {
                input: "object.method(arg1, arg2)",
                expected_caller: vec!["object", "method"],
                expected_arguments: vec!["arg1", "arg2"],
            },
            CallTestCase {
                input: "Namespace.Class.staticMethod(param1, nestedCall(param2,param3))",
                expected_caller: vec!["Namespace", "Class", "staticMethod"],
                expected_arguments: vec!["param1", "nestedCall(param2,param3)"],
            },
            // lambda test
            CallTestCase {
                input: r#"
$$0.writeOptional(this.sourcePosition, ($$0x, $$1) -> {
    $$0x.writeDouble($$1.x());
    $$0x.writeDouble($$1.y());
    $$0x.writeDouble($$1.z());
});                "#,
                expected_caller: vec!["$$0", "writeOptional"],
                expected_arguments: vec![
                    "this.sourcePosition",
                    r#"($$0x, $$1) -> {
    $$0x.writeDouble($$1.x());
    $$0x.writeDouble($$1.y());
    $$0x.writeDouble($$1.z());
}"#,
                ],
            },
        ];

        for (i, case) in test_cases.iter().enumerate() {
            println!("Running test case {}", i);
            let call = extract_call(case.input);
            println!("Extracted call: {:?}", call);
            assert_eq!(
                call.caller_components,
                case.expected_caller
                    .iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<String>>()
            );
            assert_eq!(
                call.arguments,
                case.expected_arguments
                    .iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<String>>()
            );
        }
    }

    struct StatementTestCase {
        input: &'static str,
        expected: Vec<Statement>,
    }

    #[test]
    fn test_extract_statements() {
        let test_cases = vec![
            StatementTestCase {
                input: "int x = 0; if (x < 10) { x++; }",
                expected: vec![
                    Statement::Assignment("int x = 0".to_string()),
                    Statement::Control("if (x < 10) { x++; }".to_string()),
                ],
            },
            StatementTestCase {
                input: "doSomething(arg1, arg2); for (int i = 0; i < 10; i++) { \
                        doSomethingElse(); }",
                expected: vec![
                    Statement::Call(extract_call("doSomething(arg1, arg2)")),
                    Statement::Control(
                        "for (int i = 0; i < 10; i++) { doSomethingElse(); }".to_string(),
                    ),
                ],
            },
        ];

        for (i, case) in test_cases.iter().enumerate() {
            println!("Running test case {}", i);
            let statements = extract_statements(case.input);
            println!("Extracted statements: {:?}", statements);
            println!("Expected statements: {:?}", case.expected);
            assert_eq!(statements.len(), case.expected.len());
            for (stmt, expected) in statements.iter().zip(case.expected.iter()) {
                match (stmt, expected) {
                    (Statement::Call(c1), Statement::Call(c2)) => {
                        assert_eq!(c1.caller_components, c2.caller_components);
                        assert_eq!(c1.arguments, c2.arguments);
                    }
                    (Statement::Assignment(a1), Statement::Assignment(a2)) => {
                        assert_eq!(a1, a2);
                    }
                    (Statement::Control(c1), Statement::Control(c2)) => {
                        assert_eq!(c1, c2);
                    }
                    _ => panic!("Mismatched statement types"),
                }
            }
        }
    }

    #[test]
    fn test_extract_parens_content() {
        let input = "functionCall(arg1, nestedCall(arg2, arg3), arg4)";
        let (content, start_index, end_index) = extract_parens_content(input);
        assert_eq!(content, "arg1, nestedCall(arg2, arg3), arg4");
        assert_eq!(start_index, input.find('(').unwrap());
        assert_eq!(end_index, input.rfind(')').unwrap());
    }
}
