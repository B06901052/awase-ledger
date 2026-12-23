//! 使用 rust_decimal 的無浮點金額解析、格式化與簡易計算機求值

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use std::str::FromStr;

use crate::{CoreError, CoreResult};

/// 此專案資料庫與前端統一以 minor_unit = 2（元 × 100）儲存，避免 CSV／同步跨幣別換算出現 100 倍落差。
pub const STORAGE_SCALE: u32 = 2;

pub fn currency_scale(_currency: &str) -> u32 {
    STORAGE_SCALE
}

/// 將十進位字串（如 "123.45"）安全轉為整數最小單位 (scale=2 -> 12345)
pub fn parse_decimal_to_minor(input: &str, scale: u32) -> CoreResult<i64> {
    let cleaned = input.trim().replace(',', "");
    if cleaned.is_empty() {
        return Err(CoreError::Validation("金額不可為空".into()));
    }
    let dec = Decimal::from_str(&cleaned)
        .map_err(|_| CoreError::Validation(format!("無效金額格式: {input}")))?;
    decimal_to_minor(dec, scale)
}

pub fn decimal_to_minor(dec: Decimal, scale: u32) -> CoreResult<i64> {
    let factor = Decimal::from(10i64.pow(scale));
    let scaled = (dec * factor).round();
    scaled
        .to_i64()
        .ok_or_else(|| CoreError::Validation("金額超出整數範圍".into()))
}

/// 安全計算含 + - * / () 的四則運算字串（使用 Decimal，避免 JS 浮點誤差）
pub fn eval_amount_expr(expr: &str) -> CoreResult<Decimal> {
    let normalized = expr.replace('×', "*").replace('÷', "/").replace(',', "");
    let tokens = tokenize(&normalized)?;
    if tokens.is_empty() {
        return Err(CoreError::Validation("計算式不可為空".into()));
    }
    let mut parser = Parser { tokens, pos: 0 };
    let val = parser.parse_expr()?;
    if parser.pos != parser.tokens.len() {
        return Err(CoreError::Validation("計算式格式錯誤".into()));
    }
    Ok(val)
}

#[derive(Debug, Clone)]
enum Token {
    Num(Decimal),
    Plus,
    Minus,
    Mul,
    Div,
    LParen,
    RParen,
}

fn tokenize(s: &str) -> CoreResult<Vec<Token>> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            ' ' | '\t' | '\n' => i += 1,
            '+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            '*' => {
                tokens.push(Token::Mul);
                i += 1;
            }
            '/' => {
                tokens.push(Token::Div);
                i += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let slice: String = chars[start..i].iter().collect();
                let num = Decimal::from_str(&slice)
                    .map_err(|_| CoreError::Validation(format!("無效數字: {slice}")))?;
                tokens.push(Token::Num(num));
            }
            other => {
                return Err(CoreError::Validation(format!(
                    "計算式包含不支援字元: {other}"
                )));
            }
        }
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn parse_expr(&mut self) -> CoreResult<Decimal> {
        let mut left = self.parse_term()?;
        while self.pos < self.tokens.len() {
            match self.tokens[self.pos] {
                Token::Plus => {
                    self.pos += 1;
                    left += self.parse_term()?;
                }
                Token::Minus => {
                    self.pos += 1;
                    left -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> CoreResult<Decimal> {
        let mut left = self.parse_factor()?;
        while self.pos < self.tokens.len() {
            match self.tokens[self.pos] {
                Token::Mul => {
                    self.pos += 1;
                    left *= self.parse_factor()?;
                }
                Token::Div => {
                    self.pos += 1;
                    let right = self.parse_factor()?;
                    if right.is_zero() {
                        return Err(CoreError::Validation("不可除以 0".into()));
                    }
                    left /= right;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_factor(&mut self) -> CoreResult<Decimal> {
        if self.pos >= self.tokens.len() {
            return Err(CoreError::Validation("計算式不完整".into()));
        }
        match self.tokens[self.pos].clone() {
            Token::Plus => {
                self.pos += 1;
                self.parse_factor()
            }
            Token::Minus => {
                self.pos += 1;
                Ok(-self.parse_factor()?)
            }
            Token::Num(n) => {
                self.pos += 1;
                Ok(n)
            }
            Token::LParen => {
                self.pos += 1;
                let inner = self.parse_expr()?;
                match self.tokens.get(self.pos) {
                    Some(Token::RParen) => {
                        self.pos += 1;
                        Ok(inner)
                    }
                    _ => Err(CoreError::Validation("缺少右括號 )".into())),
                }
            }
            _ => Err(CoreError::Validation("計算式語法錯誤".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_decimal_amounts_safely() {
        assert_eq!(parse_decimal_to_minor("1,234.50", 2).unwrap(), 123_450);
        assert_eq!(parse_decimal_to_minor("500", 2).unwrap(), 50_000);
        assert_eq!(parse_decimal_to_minor("1200", 0).unwrap(), 1_200);
    }

    #[test]
    fn evaluates_calculator_expressions() {
        let val = eval_amount_expr("100 + 50 × 2").unwrap();
        assert_eq!(decimal_to_minor(val, 2).unwrap(), 20_000);
        let div = eval_amount_expr("(300 - 60) ÷ 3").unwrap();
        assert_eq!(decimal_to_minor(div, 2).unwrap(), 8_000);
        assert!(eval_amount_expr("10 / 0").is_err());
    }
}
