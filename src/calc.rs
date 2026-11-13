//! A small calculator for the search box: + - * / % ^, parentheses, a few functions.

struct Parser {
    chars: Vec<char>,
    pos: usize,
    /// How many operators or functions were used; a bare number is not worth showing.
    operators: usize,
}

/// Evaluates `input` when it looks like arithmetic. Trigonometry works in radians.
pub fn evaluate(input: &str) -> Option<f64> {
    let mut parser = Parser {
        chars: input.chars().filter(|c| !c.is_whitespace()).collect(),
        pos: 0,
        operators: 0,
    };
    if parser.chars.is_empty() {
        return None;
    }
    let value = parser.expression()?;
    if parser.pos != parser.chars.len() || parser.operators == 0 || !value.is_finite() {
        return None;
    }
    Some(value)
}

/// Formats a result without trailing zeros: `80`, `2.5`, `0.3333333333`.
pub fn format(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        return format!("{}", value as i64);
    }
    let text = format!("{:.10}", value);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expression(&mut self) -> Option<f64> {
        let mut value = self.term()?;
        loop {
            if self.eat('+') {
                self.operators += 1;
                value += self.term()?;
            } else if self.eat('-') {
                self.operators += 1;
                value -= self.term()?;
            } else {
                return Some(value);
            }
        }
    }

    fn term(&mut self) -> Option<f64> {
        let mut value = self.power()?;
        loop {
            if self.eat('*') || self.eat('\u{d7}') {
                self.operators += 1;
                value *= self.power()?;
            } else if self.eat('/') || self.eat('\u{f7}') {
                self.operators += 1;
                value /= self.power()?;
            } else if self.eat('%') {
                self.operators += 1;
                value %= self.power()?;
            } else {
                return Some(value);
            }
        }
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.unary()?;
        if self.eat('^') {
            self.operators += 1;
            let exponent = self.power()?;
            return Some(base.powf(exponent));
        }
        Some(base)
    }

    fn unary(&mut self) -> Option<f64> {
        if self.eat('-') {
            return Some(-self.unary()?);
        }
        if self.eat('+') {
            return self.unary();
        }
        self.primary()
    }

    fn primary(&mut self) -> Option<f64> {
        if self.eat('(') {
            let value = self.expression()?;
            if !self.eat(')') {
                return None;
            }
            return Some(value);
        }
        let c = self.peek()?;
        if c.is_ascii_digit() || c == '.' {
            self.number()
        } else if c.is_alphabetic() {
            self.word()
        } else {
            None
        }
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '.' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        text.parse().ok()
    }

    fn word(&mut self) -> Option<f64> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_alphabetic() {
                self.pos += 1;
            } else {
                break;
            }
        }
        let word: String = self.chars[start..self.pos]
            .iter()
            .collect::<String>()
            .to_lowercase();

        if word == "pi" {
            return Some(std::f64::consts::PI);
        }
        if word == "e" {
            return Some(std::f64::consts::E);
        }

        if !self.eat('(') {
            return None;
        }
        let argument = self.expression()?;
        if !self.eat(')') {
            return None;
        }
        self.operators += 1;
        match word.as_str() {
            "sqrt" => Some(argument.sqrt()),
            "abs" => Some(argument.abs()),
            "sin" => Some(argument.sin()),
            "cos" => Some(argument.cos()),
            "tan" => Some(argument.tan()),
            "ln" => Some(argument.ln()),
            "log" => Some(argument.log10()),
            "round" => Some(argument.round()),
            "floor" => Some(argument.floor()),
            "ceil" => Some(argument.ceil()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_arithmetic() {
        assert_eq!(evaluate("2+2*3"), Some(8.0));
        assert_eq!(evaluate("24*3+8"), Some(80.0));
        assert_eq!(evaluate("(1+2)^2"), Some(9.0));
        assert_eq!(evaluate("10/4"), Some(2.5));
        assert_eq!(evaluate("-3 + 5"), Some(2.0));
        assert_eq!(evaluate("2^3^2"), Some(512.0));
        assert_eq!(evaluate("17 % 5"), Some(2.0));
        assert_eq!(evaluate("sqrt(16)+1"), Some(5.0));
    }

    #[test]
    fn ignores_things_that_are_not_sums() {
        assert_eq!(evaluate("42"), None);
        assert_eq!(evaluate("pi"), None);
        assert_eq!(evaluate("firefox"), None);
        assert_eq!(evaluate("1/0"), None);
        assert_eq!(evaluate("2+"), None);
        assert_eq!(evaluate("(1+2"), None);
        assert_eq!(evaluate(""), None);
    }

    #[test]
    fn formats_results_without_trailing_zeros() {
        assert_eq!(format(80.0), "80");
        assert_eq!(format(2.5), "2.5");
        assert_eq!(format(1.0 / 3.0), "0.3333333333");
        assert_eq!(format(0.1 + 0.2), "0.3");
        assert_eq!(format(-4.0), "-4");
    }
}
