#[derive(Debug, Clone, PartialEq, Eq)]
enum SExpr {
    Atom(String),
    List(Vec<SExpr>),
}

#[derive(Debug)]
struct Parser {
    tokens: Vec<String>,
    position: usize,
}

impl Parser {
    fn new(script: &str) -> Result<Self, String> {
        Ok(Self {
            tokens: tokenize(script)?,
            position: 0,
        })
    }

    fn parse(&mut self) -> Result<Vec<SExpr>, String> {
        let mut expressions = Vec::new();
        while self.position < self.tokens.len() {
            expressions.push(self.parse_expr()?);
        }
        Ok(expressions)
    }

    fn parse_expr(&mut self) -> Result<SExpr, String> {
        if self.position >= self.tokens.len() {
            return Err("Unexpected end of input".to_string());
        }

        let token = &self.tokens[self.position];
        if token == "(" {
            self.position += 1;
            let mut elements = Vec::new();
            while self.position < self.tokens.len() && self.tokens[self.position] != ")" {
                elements.push(self.parse_expr()?);
            }
            if self.position >= self.tokens.len() {
                return Err("Missing closing parenthesis".to_string());
            }
            self.position += 1;
            Ok(SExpr::List(elements))
        } else if token == ")" {
            Err("Unexpected closing parenthesis".to_string())
        } else {
            self.position += 1;
            Ok(SExpr::Atom(token.clone()))
        }
    }
}

fn tokenize(script: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut current_token = String::new();
    let mut in_string = false;
    let mut escape_next = false;
    let mut chars = script.chars().peekable();

    while let Some(ch) = chars.next() {
        if escape_next {
            current_token.push(ch);
            escape_next = false;
            continue;
        }

        match ch {
            '\\' if in_string => {
                escape_next = true;
                current_token.push(ch);
            }
            '#' if !in_string && chars.peek() == Some(&'\\') => {
                if !current_token.is_empty() {
                    tokens.push(current_token.clone());
                    current_token.clear();
                }
                current_token.push(ch);
                if let Some(backslash) = chars.next() {
                    current_token.push(backslash);
                }
                if let Some(ch) = chars.next() {
                    current_token.push(ch);
                    if ch.is_alphabetic() {
                        while let Some(next) = chars.peek() {
                            if next.is_whitespace() || *next == '(' || *next == ')' {
                                break;
                            }
                            if let Some(next) = chars.next() {
                                current_token.push(next);
                            }
                        }
                    }
                }
                tokens.push(current_token.clone());
                current_token.clear();
            }
            '#' if !in_string && chars.peek() == Some(&'|') => {
                if !current_token.is_empty() {
                    tokens.push(current_token.clone());
                    current_token.clear();
                }
                chars.next();
                let mut depth = 1;
                while let Some(comment_ch) = chars.next() {
                    if comment_ch == '#' && chars.peek() == Some(&'|') {
                        chars.next();
                        depth += 1;
                    } else if comment_ch == '|' && chars.peek() == Some(&'#') {
                        chars.next();
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                }
                if depth != 0 {
                    return Err("Unterminated block comment".to_string());
                }
            }
            ';' if !in_string => {
                if !current_token.is_empty() {
                    tokens.push(current_token.clone());
                    current_token.clear();
                }
                for ch in chars.by_ref() {
                    if ch == '\n' {
                        break;
                    }
                }
            }
            '"' => {
                current_token.push(ch);
                if in_string {
                    tokens.push(current_token.clone());
                    current_token.clear();
                }
                in_string = !in_string;
            }
            '(' | ')' if !in_string => {
                if !current_token.is_empty() {
                    tokens.push(current_token.clone());
                    current_token.clear();
                }
                tokens.push(ch.to_string());
            }
            ch if ch.is_whitespace() && !in_string => {
                if !current_token.is_empty() {
                    tokens.push(current_token.clone());
                    current_token.clear();
                }
            }
            _ => current_token.push(ch),
        }
    }

    if !current_token.is_empty() {
        tokens.push(current_token);
    }
    Ok(tokens)
}

const FORBIDDEN_FORMS: &[&str] = &[
    "steel_query_sql",
    "define",
    "define-syntax",
    "define-values",
    "set!",
    "set-car!",
    "set-cdr!",
    "set-box!",
    "box-set!",
    "vector-set!",
    "mutable-vector-set!",
    "string-set!",
    "bytes-set!",
    "hash-set!",
    "hash-remove!",
    "eval",
    "load",
    "require",
];

pub(crate) fn validate_script_is_read_only(script: &str) -> Result<(), String> {
    let mut parser =
        Parser::new(script).map_err(|error| format!("Script parsing failed: {error}"))?;
    let expressions = parser
        .parse()
        .map_err(|error| format!("Script parsing failed: {error}"))?;
    for expression in &expressions {
        validate_expr_is_read_only(expression)?;
    }
    Ok(())
}

fn validate_expr_is_read_only(expression: &SExpr) -> Result<(), String> {
    match expression {
        SExpr::Atom(_) => Ok(()),
        SExpr::List(elements) => {
            if let Some(SExpr::Atom(form)) = elements.first() {
                if FORBIDDEN_FORMS.contains(&form.as_str()) {
                    return Err(format!(
                        "Steel script form '{}' is not allowed in table scripts",
                        form
                    ));
                }
            }
            for element in elements {
                validate_expr_is_read_only(element)?;
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::validate_script_is_read_only;

    #[test]
    fn rejects_mutating_forms() {
        let error = validate_script_is_read_only(r#"(begin (define leaked "value") leaked)"#)
            .expect_err("define must be rejected");
        assert!(error.contains("define"));
    }

    #[test]
    fn ignores_forbidden_words_in_strings_and_comments() {
        assert!(
            validate_script_is_read_only(
                r#"; (define leaked "value")
(string-append "define" "")"#
            )
            .is_ok()
        );
    }
}
