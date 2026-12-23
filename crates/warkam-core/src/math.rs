//! Safe pure-Rust recursive-descent arithmetic evaluator shared across inference and capabilities.

use crate::error::{Result, WarkamError};

pub fn eval_math_expression(expr: &str) -> Result<f64> {
    let mut parser = Parser {
        bytes: expr.as_bytes(),
        pos: 0,
    };
    let val = parser.parse_expr()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(WarkamError::Validation(format!(
            "unexpected trailing token at position {} in '{expr}'",
            parser.pos
        )));
    }
    if !val.is_finite() {
        return Err(WarkamError::Validation(
            "math evaluation produced non-finite value".to_string(),
        ));
    }
    Ok(val)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_expr(&mut self) -> Result<f64> {
        let mut lhs = self.parse_term()?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    lhs += self.parse_term()?;
                }
                Some(b'-') => {
                    self.pos += 1;
                    lhs -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_term(&mut self) -> Result<f64> {
        let mut lhs = self.parse_factor()?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'*') => {
                    self.pos += 1;
                    lhs *= self.parse_factor()?;
                }
                Some(b'/') => {
                    self.pos += 1;
                    let rhs = self.parse_factor()?;
                    if rhs == 0.0 {
                        return Err(WarkamError::Validation("division by zero".to_string()));
                    }
                    lhs /= rhs;
                }
                Some(b'%') => {
                    self.pos += 1;
                    let rhs = self.parse_factor()?;
                    if rhs == 0.0 {
                        return Err(WarkamError::Validation("modulo by zero".to_string()));
                    }
                    lhs %= rhs;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_factor(&mut self) -> Result<f64> {
        self.skip_ws();
        match self.peek() {
            Some(b'+') => {
                self.pos += 1;
                self.parse_factor()
            }
            Some(b'-') => {
                self.pos += 1;
                Ok(-self.parse_factor()?)
            }
            Some(b'(') => {
                self.pos += 1;
                let v = self.parse_expr()?;
                self.skip_ws();
                if self.peek() != Some(b')') {
                    return Err(WarkamError::Validation("unclosed parenthesis".to_string()));
                }
                self.pos += 1;
                Ok(v)
            }
            _ => self.parse_number(),
        }
    }

    fn parse_number(&mut self) -> Result<f64> {
        self.skip_ws();
        let start = self.pos;
        let mut seen_dot = false;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else if b == b'.' && !seen_dot {
                seen_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if start == self.pos {
            return Err(WarkamError::Validation(format!(
                "expected number at position {}",
                self.pos
            )));
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| WarkamError::Validation("invalid utf-8 in number".to_string()))?;
        s.parse::<f64>()
            .map_err(|e| WarkamError::Validation(format!("invalid number '{s}': {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_unary_parens_and_modulo() {
        assert_eq!(eval_math_expression("2 + 3 * (4 + 6)").unwrap(), 32.0);
        assert_eq!(eval_math_expression("-(2 + 3) * 4").unwrap(), -20.0);
        assert_eq!(eval_math_expression("17 % 5").unwrap(), 2.0);
        assert!(eval_math_expression("10 / 0").is_err());
    }
}
