use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[cfg(test)]
use proptest::prelude::*;
#[cfg(test)]
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CalculateParams {
    pub expression: String,
    #[serde(default)]
    pub round_to: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalculateResult {
    pub result: String,
}

#[derive(Error, Debug)]
pub enum CalculateError {
    #[error("Invalid expression: {0}")]
    ParseError(String),

    #[error("Division by zero")]
    DivisionByZero,

    #[error("Overflow: {0}")]
    Overflow(String),
}

pub fn calculate(expression: &str, round_to: Option<u32>) -> Result<String, CalculateError> {
    let tokens = tokenize(expression)?;
    let decimal = evaluate(&tokens)?;
    let rounded = match round_to {
        Some(places) => decimal.round_dp(places),
        None => decimal,
    };
    Ok(format_decimal(rounded))
}

fn tokenize(expr: &str) -> Result<Vec<Token>, CalculateError> {
    let mut tokens = Vec::new();
    let mut i = 0;
    let chars: Vec<char> = expr.chars().collect();

    while i < chars.len() {
        let ch = chars[i];

        if ch.is_whitespace() {
            i += 1;
            continue;
        }

        match ch {
            '+' | '-' | '*' | '/' | '(' | ')' => {
                tokens.push(Token::Op(ch));
                i += 1;
            }
            '.' | '0'..='9' => {
                let mut num = String::new();
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    num.push(chars[i]);
                    i += 1;
                }
                let val: Decimal = num.parse().map_err(|_| {
                    CalculateError::ParseError(format!("Invalid number: '{}'", num))
                })?;
                tokens.push(Token::Num(val));
            }
            _ => {
                return Err(CalculateError::ParseError(format!(
                    "Unexpected character: '{}'",
                    ch
                )));
            }
        }
    }

    Ok(tokens)
}

fn evaluate(tokens: &[Token]) -> Result<Decimal, CalculateError> {
    let (idx, val) = parse_expression(tokens, 0)?;
    if idx != tokens.len() {
        return Err(CalculateError::ParseError(
            "Unexpected tokens after expression".to_string(),
        ));
    }
    Ok(val)
}

fn parse_expression(tokens: &[Token], mut pos: usize) -> Result<(usize, Decimal), CalculateError> {
    let mut result = parse_term(tokens, pos)?;
    pos = result.0;
    result = (result.0, result.1);

    while pos < tokens.len() {
        match &tokens[pos] {
            Token::Op('+') => {
                pos += 1;
                let (new_pos, right) = parse_term(tokens, pos)?;
                result = (new_pos, result.1 + right);
                pos = new_pos;
            }
            Token::Op('-') => {
                pos += 1;
                let (new_pos, right) = parse_term(tokens, pos)?;
                result = (new_pos, result.1 - right);
                pos = new_pos;
            }
            _ => break,
        }
    }

    Ok(result)
}

fn parse_term(tokens: &[Token], mut pos: usize) -> Result<(usize, Decimal), CalculateError> {
    let mut result = parse_unary(tokens, pos)?;
    pos = result.0;
    result = (result.0, result.1);

    while pos < tokens.len() {
        match &tokens[pos] {
            Token::Op('*') => {
                pos += 1;
                let (new_pos, right) = parse_unary(tokens, pos)?;
                result = (new_pos, result.1 * right);
                pos = new_pos;
            }
            Token::Op('/') => {
                pos += 1;
                let (new_pos, right) = parse_unary(tokens, pos)?;
                if right.is_zero() {
                    return Err(CalculateError::DivisionByZero);
                }
                result = (new_pos, result.1 / right);
                pos = new_pos;
            }
            _ => break,
        }
    }

    Ok(result)
}

fn parse_unary(tokens: &[Token], pos: usize) -> Result<(usize, Decimal), CalculateError> {
    if pos < tokens.len() {
        match &tokens[pos] {
            Token::Op('-') => {
                let (new_pos, val) = parse_factor(tokens, pos + 1)?;
                Ok((new_pos, -val))
            }
            Token::Op('+') => parse_factor(tokens, pos + 1),
            _ => parse_factor(tokens, pos),
        }
    } else {
        Err(CalculateError::ParseError(
            "Unexpected end of expression".to_string(),
        ))
    }
}

fn parse_factor(tokens: &[Token], pos: usize) -> Result<(usize, Decimal), CalculateError> {
    if pos >= tokens.len() {
        return Err(CalculateError::ParseError(
            "Unexpected end of expression".to_string(),
        ));
    }

    match &tokens[pos] {
        Token::Num(val) => Ok((pos + 1, *val)),
        Token::Op('(') => {
            let (new_pos, val) = parse_expression(tokens, pos + 1)?;
            if new_pos < tokens.len() && matches!(&tokens[new_pos], Token::Op(')')) {
                Ok((new_pos + 1, val))
            } else {
                Err(CalculateError::ParseError(
                    "Missing closing parenthesis".to_string(),
                ))
            }
        }
        _ => Err(CalculateError::ParseError(format!(
            "Unexpected token: {:?}",
            tokens[pos]
        ))),
    }
}

fn format_decimal(val: Decimal) -> String {
    let s = val.to_string();
    if s.contains('.') {
        let trimmed = s.trim_end_matches('0').trim_end_matches('.').to_string();
        if trimmed.is_empty() || trimmed == "-" {
            "0".to_string()
        } else {
            trimmed
        }
    } else {
        s
    }
}

#[derive(Debug, Clone)]
enum Token {
    Num(Decimal),
    Op(char),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_addition() {
        assert_eq!(calculate("2 + 3", None).unwrap(), "5");
    }

    #[test]
    fn test_multiplication() {
        assert_eq!(calculate("100.50 * 3", None).unwrap(), "301.5");
    }

    #[test]
    fn test_operator_precedence() {
        assert_eq!(calculate("2 + 3 * 4", None).unwrap(), "14");
    }

    #[test]
    fn test_parentheses() {
        assert_eq!(calculate("(2 + 3) * 4", None).unwrap(), "20");
    }

    #[test]
    fn test_division_round_to() {
        assert_eq!(calculate("10 / 3", Some(2)).unwrap(), "3.33");
    }

    #[test]
    fn test_division_by_zero() {
        assert!(matches!(
            calculate("1 / 0", None),
            Err(CalculateError::DivisionByZero)
        ));
    }

    #[test]
    fn test_parse_error() {
        assert!(calculate("1 @ 2", None).is_err());
    }

    #[test]
    fn test_negative() {
        assert_eq!(calculate("-5 + 3", None).unwrap(), "-2");
    }

    #[test]
    fn test_complex_expression() {
        assert_eq!(calculate("((10 + 5) * 2) / 3", Some(2)).unwrap(), "10");
    }

    #[test]
    fn test_decimal_precision() {
        assert_eq!(calculate("0.1 + 0.2", None).unwrap(), "0.3");
    }

    #[test]
    fn test_large_numbers() {
        assert_eq!(calculate("999999.99 * 2", None).unwrap(), "1999999.98");
    }

    proptest! {
        #[test]
        fn test_calculator_addition_roundtrip(
            a in 0.0..10000.0f64,
            b in 0.0..10000.0f64
        ) {
            let expr = format!("{} + {}", a, b);
            if let Ok(result) = calculate(&expr, Some(6)) {
                let expected = Decimal::from_f64(a + b).unwrap();
                let parsed: Decimal = result.parse().unwrap();
                prop_assert!(
                    (parsed - expected).abs() < Decimal::new(1, 3),
                    "Expression: {}, Result: {}, Expected: ~{}",
                    expr, result, expected
                );
            }
        }
    }
}
