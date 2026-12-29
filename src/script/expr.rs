use super::{HashMap, number};
use anyhow::{Context, Result, bail, ensure};
use rand::Rng;
use rand_chacha::ChaCha8Rng;

pub type Bindings = HashMap<String, String>;

// Expressions occupy one token. Parse only numbers, variables and arithmetic,
// never a host language. Recursion is limited even for malformed input.
struct Parser<'a> {
    rest: &'a str,
    vars: &'a Bindings,
    rng: &'a mut ChaCha8Rng,
}

pub fn evaluate(token: &str, vars: &Bindings, rng: &mut ChaCha8Rng) -> Result<String> {
    if !token.starts_with('(') && !token.starts_with("rand(") && !token.starts_with("round(") {
        return Ok(token.to_owned());
    }
    let mut p = Parser {
        rest: token,
        vars,
        rng,
    };
    let value = p.sum(0)?;
    ensure!(p.rest.is_empty(), "unexpected '{}' in {token}", p.rest);
    Ok(value.to_string())
}

impl Parser<'_> {
    fn eat(&mut self, prefix: &str) -> bool {
        if let Some(rest) = self.rest.strip_prefix(prefix) {
            self.rest = rest;
            return true;
        }
        false
    }

    fn sum(&mut self, depth: usize) -> Result<f32> {
        let mut value = self.product(depth)?;
        loop {
            if self.eat("+") {
                value += self.product(depth)?;
            } else if self.eat("-") {
                value -= self.product(depth)?;
            } else {
                break;
            }
        }
        ensure!(
            value.abs() <= 100_000.,
            "expression must be finite and within ±100000"
        );
        Ok(value)
    }

    fn product(&mut self, depth: usize) -> Result<f32> {
        let mut value = self.atom(depth)?;
        loop {
            if self.eat("*") {
                value *= self.atom(depth)?;
            } else if self.eat("/") {
                let divisor = self.atom(depth)?;
                ensure!(divisor != 0., "division by zero");
                value /= divisor;
            } else {
                break;
            }
        }
        Ok(value)
    }

    fn atom(&mut self, depth: usize) -> Result<f32> {
        ensure!(depth < 32, "expression nesting too deep");
        if self.eat("+") {
            return self.atom(depth + 1);
        }
        if self.eat("-") {
            return Ok(-self.atom(depth + 1)?);
        }
        if self.eat("$") {
            let end = self
                .rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(self.rest.len());
            let name = &self.rest[..end];
            self.rest = &self.rest[end..];
            return number(
                self.vars
                    .get(name)
                    .with_context(|| format!("unknown variable ${name}"))?,
            );
        }
        if self.eat("rand(") {
            let low = self.sum(depth + 1)?;
            ensure!(self.eat(".."), "expected rand(MIN..MAX)");
            let high = self.sum(depth + 1)?;
            ensure!(
                self.eat(")") && low < high,
                "rand needs MIN < MAX and closing )"
            );
            return Ok(self.rng.random_range(low..high));
        }
        let round = self.eat("round(");
        if round || self.eat("(") {
            let value = self.sum(depth + 1)?;
            ensure!(self.eat(")"), "expected closing )");
            if round {
                return Ok(value.round());
            }
            return Ok(value);
        }
        let start = self.rest;
        while self.rest.starts_with(|c: char| c.is_ascii_digit())
            || (self.rest.starts_with('.') && !self.rest.starts_with(".."))
        {
            self.rest = &self.rest[1..];
        }
        if start.len() == self.rest.len() {
            bail!("expected number or variable near '{}'", self.rest);
        }
        if self.eat("e") || self.eat("E") {
            if !self.eat("-") {
                self.eat("+");
            }
            while self.rest.starts_with(|c: char| c.is_ascii_digit()) {
                self.rest = &self.rest[1..];
            }
        }
        number(&start[..start.len() - self.rest.len()])
    }
}
