use super::ast::*;
use super::lexer::lex;
use super::parser::Parser;
use crate::error::{CadError, CadResult};
use crate::piston::{build_piston, PistonParams};
use crate::solid::{fragments, Solid};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub enum Value {
    Number(f64),
    Bool(bool),
    Vector(Vec<Value>),
    Range {
        start: f64,
        step: f64,
        end: f64,
    },
    Undef,
}

impl Value {
    fn as_number(&self, line: usize, column: usize) -> CadResult<f64> {
        match self {
            Value::Number(n) => Ok(*n),
            Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
            _ => Err(CadError::new("expected a number", line, column)),
        }
    }

    fn truthy(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Number(n) => *n != 0.0,
            Value::Vector(v) => !v.is_empty(),
            Value::Range { .. } => true,
            Value::Undef => false,
        }
    }
}

#[derive(Clone)]
struct Scope {
    vars: HashMap<String, Value>,
}

pub struct EvalOutput {
    pub solid: Solid,
    pub params: serde_json::Value,
    pub piston: Option<PistonParams>,
    pub preset_hint: String,
}

pub fn evaluate_source(source: &str) -> CadResult<EvalOutput> {
    let tokens = lex(source)?;
    let mut parser = Parser::new(tokens);
    let program = parser.parse_program()?;
    let mut ev = Evaluator::new();
    let solid = ev.eval_stmts(&program.stmts)?;
    Ok(EvalOutput {
        solid,
        params: ev.params_json(),
        piston: ev.last_piston,
        preset_hint: ev.preset_hint,
    })
}

struct Evaluator {
    scopes: Vec<Scope>,
    last_piston: Option<PistonParams>,
    preset_hint: String,
}

impl Evaluator {
    fn new() -> Self {
        let mut vars = HashMap::new();
        vars.insert("$fn".into(), Value::Number(0.0));
        vars.insert("$fa".into(), Value::Number(12.0));
        vars.insert("$fs".into(), Value::Number(2.0));
        vars.insert("pi".into(), Value::Number(std::f64::consts::PI));
        Self {
            scopes: vec![Scope { vars }],
            last_piston: None,
            preset_hint: "script".into(),
        }
    }

    fn params_json(&self) -> serde_json::Value {
        let mut map = serde_json::Map::new();
        if let Some(scope) = self.scopes.first() {
            for (k, v) in &scope.vars {
                if let Some(j) = value_to_json(v) {
                    map.insert(k.clone(), j);
                }
            }
        }
        if let Some(p) = &self.last_piston {
            map.insert(
                "piston".into(),
                serde_json::to_value(p).unwrap_or(serde_json::Value::Null),
            );
        }
        serde_json::Value::Object(map)
    }

    fn eval_stmts(&mut self, stmts: &[Stmt]) -> CadResult<Solid> {
        let mut solids = Vec::new();
        for stmt in stmts {
            match stmt {
                Stmt::Assign {
                    name,
                    special,
                    expr,
                    line,
                    column,
                } => {
                    let value = self.eval_expr(expr)?;
                    let key = if *special {
                        format!("${name}")
                    } else {
                        name.clone()
                    };
                    self.set_var(&key, value, *line, *column);
                }
                Stmt::Geometry(g) => {
                    let solid = self.eval_geom(g)?;
                    if !solid.manifold.is_empty() {
                        solids.push(solid);
                    }
                }
            }
        }
        Solid::union_all(&solids)
    }

    fn set_var(&mut self, name: &str, value: Value, _line: usize, _column: usize) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.vars.insert(name.to_string(), value);
        }
    }

    fn lookup(&self, name: &str) -> Option<Value> {
        for scope in self.scopes.iter().rev() {
            if let Some(v) = scope.vars.get(name) {
                return Some(v.clone());
            }
        }
        None
    }

    fn special_num(&self, name: &str, default: f64) -> f64 {
        self.lookup(name)
            .and_then(|v| v.as_number(1, 1).ok())
            .unwrap_or(default)
    }

    fn eval_geom(&mut self, geom: &Geom) -> CadResult<Solid> {
        match geom {
            Geom::Block(stmts) => self.eval_stmts(stmts),
            Geom::If {
                cond,
                then_branch,
                else_branch,
                ..
            } => {
                if self.eval_expr(cond)?.truthy() {
                    self.eval_geom(then_branch)
                } else if let Some(other) = else_branch {
                    self.eval_geom(other)
                } else {
                    Ok(Solid::empty())
                }
            }
            Geom::For {
                var,
                range,
                body,
                line,
                column,
            } => {
                let values = self.range_values(range, *line, *column)?;
                let mut solids = Vec::new();
                for value in values {
                    self.scopes.push(Scope {
                        vars: HashMap::new(),
                    });
                    self.set_var(var, value, *line, *column);
                    let solid = self.eval_geom(body)?;
                    self.scopes.pop();
                    if !solid.manifold.is_empty() {
                        solids.push(solid);
                    }
                }
                Solid::union_all(&solids)
            }
            Geom::Let {
                bindings,
                body,
                line,
                column,
            } => {
                self.scopes.push(Scope {
                    vars: HashMap::new(),
                });
                for (name, expr) in bindings {
                    let value = self.eval_expr(expr)?;
                    self.set_var(name, value, *line, *column);
                }
                let solid = self.eval_geom(body);
                self.scopes.pop();
                solid
            }
            Geom::Call {
                name,
                args,
                child,
                line,
                column,
            } => self.eval_geom_call(name, args, child.as_deref(), *line, *column),
        }
    }

    fn eval_geom_call(
        &mut self,
        name: &str,
        args: &[Arg],
        child: Option<&Geom>,
        line: usize,
        column: usize,
    ) -> CadResult<Solid> {
        let child_solid = if let Some(c) = child {
            self.eval_geom(c)?
        } else {
            Solid::empty()
        };
        let evaluated = self.eval_args(args)?;

        match name {
            "union" => {
                let kids = self.collect_children(child, line, column)?;
                if kids.is_empty() {
                    Ok(child_solid)
                } else {
                    Solid::union_all(&kids)
                }
            }
            "difference" => {
                let kids = self.collect_children(child, line, column)?;
                Solid::difference_all(&kids)
            }
            "intersection" => {
                let kids = self.collect_children(child, line, column)?;
                Solid::intersection_all(&kids)
            }
            "translate" => {
                let v = arg_vec3(&evaluated, 0, "v", [0.0, 0.0, 0.0], line, column)?;
                child_solid.translate(v)
            }
            "rotate" => {
                if let Some(Value::Vector(_)) = evaluated.first().map(|a| &a.1) {
                    let v = arg_vec3(&evaluated, 0, "a", [0.0, 0.0, 0.0], line, column)?;
                    child_solid.rotate_euler(v)
                } else if evaluated.len() >= 2 {
                    let angle = evaluated[0].1.as_number(line, column)?;
                    let axis = value_vec3(&evaluated[1].1, line, column)?;
                    child_solid.rotate_axis(angle, axis)
                } else {
                    let angle = arg_num(&evaluated, 0, "a", 0.0, line, column)?;
                    child_solid.rotate_euler([0.0, 0.0, angle])
                }
            }
            "scale" => {
                let v = if let Some((_, Value::Number(n))) = evaluated.first() {
                    [*n, *n, *n]
                } else {
                    arg_vec3(&evaluated, 0, "v", [1.0, 1.0, 1.0], line, column)?
                };
                child_solid.scale(v)
            }
            "mirror" => {
                let v = arg_vec3(&evaluated, 0, "v", [1.0, 0.0, 0.0], line, column)?;
                child_solid.mirror(v)
            }
            "color" | "render" | "group" => Ok(child_solid),
            "cube" => {
                let size = cube_size(&evaluated, line, column)?;
                let center = arg_bool(&evaluated, "center", false, line, column)?;
                Solid::cube(size, center)
            }
            "sphere" => {
                let r = sphere_radius(&evaluated, line, column)?;
                let segs = self.call_fn(&evaluated, r, line, column)?;
                Solid::sphere(r, segs)
            }
            "cylinder" => {
                let (h, r1, r2, center) = cylinder_dims(&evaluated, line, column)?;
                let segs = self.call_fn(&evaluated, r1.max(r2), line, column)?;
                Solid::cylinder(h, r1, r2, center, segs)
            }
            "revolve" | "lathe" | "rotate_extrude" => {
                let profile = profile_arg(&evaluated, line, column)?;
                let rmax = profile.iter().map(|p| p[0].abs()).fold(1.0, f64::max);
                let segs = self.call_fn(&evaluated, rmax, line, column)?;
                Solid::revolve(&profile, segs)
            }
            "piston" => {
                let params = piston_from_args(&evaluated, self, line, column)?;
                self.preset_hint = "parametric-piston".into();
                self.last_piston = Some(params.clone());
                build_piston(&params)
            }
            "echo" => Ok(Solid::empty()),
            other => Err(CadError::new(
                format!("unknown module '{other}'"),
                line,
                column,
            )),
        }
    }

    fn collect_children(
        &mut self,
        child: Option<&Geom>,
        _line: usize,
        _column: usize,
    ) -> CadResult<Vec<Solid>> {
        let Some(child) = child else {
            return Ok(Vec::new());
        };
        match child {
            Geom::Block(stmts) => {
                let mut solids = Vec::new();
                for stmt in stmts {
                    match stmt {
                        Stmt::Assign {
                            name,
                            special,
                            expr,
                            line,
                            column,
                        } => {
                            let value = self.eval_expr(expr)?;
                            let key = if *special {
                                format!("${name}")
                            } else {
                                name.clone()
                            };
                            self.set_var(&key, value, *line, *column);
                        }
                        Stmt::Geometry(g) => {
                            // A for-loop child contributes the union of its bodies as one operand
                            // only for union(); difference() needs each generated solid separately
                            // when the loop is the sole child. Expand loops here.
                            self.expand_geom(g, &mut solids)?;
                        }
                    }
                }
                Ok(solids)
            }
            other => {
                let mut solids = Vec::new();
                self.expand_geom(other, &mut solids)?;
                Ok(solids)
            }
        }
    }

    fn expand_geom(&mut self, geom: &Geom, out: &mut Vec<Solid>) -> CadResult<()> {
        match geom {
            Geom::For {
                var,
                range,
                body,
                line,
                column,
            } => {
                let values = self.range_values(range, *line, *column)?;
                for value in values {
                    self.scopes.push(Scope {
                        vars: HashMap::new(),
                    });
                    self.set_var(var, value, *line, *column);
                    self.expand_geom(body, out)?;
                    self.scopes.pop();
                }
                Ok(())
            }
            Geom::Block(stmts) => {
                for stmt in stmts {
                    match stmt {
                        Stmt::Assign {
                            name,
                            special,
                            expr,
                            line,
                            column,
                        } => {
                            let value = self.eval_expr(expr)?;
                            let key = if *special {
                                format!("${name}")
                            } else {
                                name.clone()
                            };
                            self.set_var(&key, value, *line, *column);
                        }
                        Stmt::Geometry(g) => self.expand_geom(g, out)?,
                    }
                }
                Ok(())
            }
            other => {
                let solid = self.eval_geom(other)?;
                if !solid.manifold.is_empty() {
                    out.push(solid);
                }
                Ok(())
            }
        }
    }

    fn call_fn(
        &self,
        args: &[(Option<String>, Value)],
        radius: f64,
        line: usize,
        column: usize,
    ) -> CadResult<i32> {
        let local = named_number(args, "$fn", line, column)?;
        let fn_override = local.unwrap_or_else(|| self.special_num("$fn", 0.0));
        let fa = self.special_num("$fa", 12.0);
        let fs = self.special_num("$fs", 2.0);
        Ok(fragments(fn_override, radius, fa, fs))
    }

    fn eval_args(&mut self, args: &[Arg]) -> CadResult<Vec<(Option<String>, Value)>> {
        let mut out = Vec::with_capacity(args.len());
        for arg in args {
            out.push((arg.name.clone(), self.eval_expr(&arg.value)?));
        }
        Ok(out)
    }

    fn range_values(&mut self, expr: &Expr, line: usize, column: usize) -> CadResult<Vec<Value>> {
        let value = self.eval_expr(expr)?;
        match value {
            Value::Range { start, step, end } => {
                if step == 0.0 {
                    return Err(CadError::new("for-loop step cannot be 0", line, column));
                }
                let mut vals = Vec::new();
                let mut x = start;
                let forward = step > 0.0;
                let mut guard = 0;
                while (forward && x <= end + 1e-9) || (!forward && x >= end - 1e-9) {
                    vals.push(Value::Number(x));
                    x += step;
                    guard += 1;
                    if guard > 10000 {
                        return Err(CadError::new("for-loop is too large", line, column));
                    }
                }
                Ok(vals)
            }
            Value::Vector(items) => Ok(items),
            Value::Number(n) => Ok(vec![Value::Number(n)]),
            _ => Err(CadError::new("for-loop needs a range or vector", line, column)),
        }
    }

    fn eval_expr(&mut self, expr: &Expr) -> CadResult<Value> {
        match expr {
            Expr::Number(n) => Ok(Value::Number(*n)),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Ident {
                name,
                special,
                line,
                column,
            } => {
                let key = if *special {
                    format!("${name}")
                } else {
                    name.clone()
                };
                self.lookup(&key).ok_or_else(|| {
                    CadError::new(format!("unknown variable '{key}'"), *line, *column)
                })
            }
            Expr::Vector(items) => {
                let mut vals = Vec::new();
                for item in items {
                    vals.push(self.eval_expr(item)?);
                }
                Ok(Value::Vector(vals))
            }
            Expr::Range { start, step, end } => {
                let s = self.eval_expr(start)?.as_number(1, 1)?;
                let e = self.eval_expr(end)?.as_number(1, 1)?;
                let st = if let Some(step) = step {
                    self.eval_expr(step)?.as_number(1, 1)?
                } else {
                    1.0
                };
                Ok(Value::Range {
                    start: s,
                    step: st,
                    end: e,
                })
            }
            Expr::Unary {
                op,
                expr,
                line,
                column,
            } => {
                let v = self.eval_expr(expr)?;
                match op {
                    super::ast::UnaryOp::Neg => match v {
                        Value::Number(n) => Ok(Value::Number(-n)),
                        Value::Vector(items) => {
                            let mut out = Vec::new();
                            for item in items {
                                out.push(Value::Number(-item.as_number(*line, *column)?));
                            }
                            Ok(Value::Vector(out))
                        }
                        _ => Err(CadError::new("unary minus needs a number", *line, *column)),
                    },
                    super::ast::UnaryOp::Not => Ok(Value::Bool(!v.truthy())),
                }
            }
            Expr::Binary {
                op,
                left,
                right,
                line,
                column,
            } => {
                let a = self.eval_expr(left)?;
                let b = self.eval_expr(right)?;
                eval_binary(*op, a, b, *line, *column)
            }
            Expr::Call {
                name,
                args,
                line,
                column,
            } => {
                let evaluated = self.eval_args(args)?;
                eval_builtin(name, &evaluated, *line, *column)
            }
            Expr::Index {
                target,
                index,
                line,
                column,
            } => {
                let t = self.eval_expr(target)?;
                let i = self.eval_expr(index)?.as_number(*line, *column)? as isize;
                match t {
                    Value::Vector(items) => {
                        if i < 0 || i as usize >= items.len() {
                            Err(CadError::new("index out of range", *line, *column))
                        } else {
                            Ok(items[i as usize].clone())
                        }
                    }
                    _ => Err(CadError::new("indexing needs a vector", *line, *column)),
                }
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                if self.eval_expr(cond)?.truthy() {
                    self.eval_expr(then_expr)
                } else {
                    self.eval_expr(else_expr)
                }
            }
        }
    }
}

fn eval_binary(op: BinaryOp, a: Value, b: Value, line: usize, column: usize) -> CadResult<Value> {
    match op {
        BinaryOp::And => return Ok(Value::Bool(a.truthy() && b.truthy())),
        BinaryOp::Or => return Ok(Value::Bool(a.truthy() || b.truthy())),
        BinaryOp::Eq => return Ok(Value::Bool(values_equal(&a, &b))),
        BinaryOp::Ne => return Ok(Value::Bool(!values_equal(&a, &b))),
        _ => {}
    }
    match (&a, &b) {
        (Value::Vector(xs), Value::Vector(ys))
            if matches!(op, BinaryOp::Add | BinaryOp::Sub) && xs.len() == ys.len() =>
        {
            let mut out = Vec::new();
            for (x, y) in xs.iter().zip(ys.iter()) {
                out.push(eval_binary(op, x.clone(), y.clone(), line, column)?);
            }
            Ok(Value::Vector(out))
        }
        (Value::Vector(xs), Value::Number(n)) if matches!(op, BinaryOp::Mul | BinaryOp::Div) => {
            let mut out = Vec::new();
            for x in xs {
                out.push(eval_binary(op, x.clone(), Value::Number(*n), line, column)?);
            }
            Ok(Value::Vector(out))
        }
        (Value::Number(n), Value::Vector(xs)) if matches!(op, BinaryOp::Mul) => {
            let mut out = Vec::new();
            for x in xs {
                out.push(eval_binary(op, Value::Number(*n), x.clone(), line, column)?);
            }
            Ok(Value::Vector(out))
        }
        _ => {
            let x = a.as_number(line, column)?;
            let y = b.as_number(line, column)?;
            let n = match op {
                BinaryOp::Add => x + y,
                BinaryOp::Sub => x - y,
                BinaryOp::Mul => x * y,
                BinaryOp::Div => {
                    if y == 0.0 {
                        return Err(CadError::new("division by zero", line, column));
                    }
                    x / y
                }
                BinaryOp::Mod => x % y,
                BinaryOp::Pow => x.powf(y),
                BinaryOp::Lt => return Ok(Value::Bool(x < y)),
                BinaryOp::Le => return Ok(Value::Bool(x <= y)),
                BinaryOp::Gt => return Ok(Value::Bool(x > y)),
                BinaryOp::Ge => return Ok(Value::Bool(x >= y)),
                _ => unreachable!(),
            };
            Ok(Value::Number(n))
        }
    }
}

fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => (x - y).abs() < 1e-12,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Vector(x), Value::Vector(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(a, b)| values_equal(a, b))
        }
        _ => false,
    }
}

fn eval_builtin(
    name: &str,
    args: &[(Option<String>, Value)],
    line: usize,
    column: usize,
) -> CadResult<Value> {
    let num = |i: usize| -> CadResult<f64> {
        args.get(i)
            .ok_or_else(|| CadError::new(format!("{name}() missing argument"), line, column))?
            .1
            .as_number(line, column)
    };
    // OpenSCAD trigonometric functions use degrees.
    let deg = |d: f64| d.to_radians();
    let out = match name {
        "sin" => deg(num(0)?).sin(),
        "cos" => deg(num(0)?).cos(),
        "tan" => deg(num(0)?).tan(),
        "asin" => num(0)?.asin().to_degrees(),
        "acos" => num(0)?.acos().to_degrees(),
        "atan" => num(0)?.atan().to_degrees(),
        "atan2" => num(0)?.atan2(num(1)?).to_degrees(),
        "sinh" => num(0)?.sinh(),
        "cosh" => num(0)?.cosh(),
        "tanh" => num(0)?.tanh(),
        "sqrt" => num(0)?.sqrt(),
        "abs" => num(0)?.abs(),
        "sign" => num(0)?.signum(),
        "floor" => num(0)?.floor(),
        "ceil" => num(0)?.ceil(),
        "round" => num(0)?.round(),
        "ln" => num(0)?.ln(),
        "log" => num(0)?.log10(),
        "exp" => num(0)?.exp(),
        "pow" => num(0)?.powf(num(1)?),
        "min" => args
            .iter()
            .map(|a| a.1.as_number(line, column))
            .collect::<CadResult<Vec<_>>>()?
            .into_iter()
            .fold(f64::INFINITY, f64::min),
        "max" => args
            .iter()
            .map(|a| a.1.as_number(line, column))
            .collect::<CadResult<Vec<_>>>()?
            .into_iter()
            .fold(f64::NEG_INFINITY, f64::max),
        "norm" => {
            let v = args
                .first()
                .ok_or_else(|| CadError::new("norm() missing argument", line, column))?;
            match &v.1 {
                Value::Vector(items) => {
                    let mut s = 0.0;
                    for item in items {
                        let n = item.as_number(line, column)?;
                        s += n * n;
                    }
                    s.sqrt()
                }
                _ => return Err(CadError::new("norm() needs a vector", line, column)),
            }
        }
        "len" => match args.first().map(|a| &a.1) {
            Some(Value::Vector(v)) => v.len() as f64,
            Some(Value::Range { start, step, end }) => {
                if *step == 0.0 {
                    0.0
                } else {
                    (((end - start) / step).floor() + 1.0).max(0.0)
                }
            }
            _ => return Err(CadError::new("len() needs a vector", line, column)),
        },
        other => {
            return Err(CadError::new(
                format!("unknown function '{other}'"),
                line,
                column,
            ))
        }
    };
    Ok(Value::Number(out))
}

fn named_number(
    args: &[(Option<String>, Value)],
    name: &str,
    line: usize,
    column: usize,
) -> CadResult<Option<f64>> {
    for (n, v) in args {
        if n.as_deref() == Some(name) {
            return Ok(Some(v.as_number(line, column)?));
        }
    }
    Ok(None)
}

fn positional(args: &[(Option<String>, Value)], index: usize) -> Option<&Value> {
    args.iter()
        .filter(|(n, _)| n.is_none())
        .nth(index)
        .map(|(_, v)| v)
}

fn arg_num(
    args: &[(Option<String>, Value)],
    index: usize,
    name: &str,
    default: f64,
    line: usize,
    column: usize,
) -> CadResult<f64> {
    if let Some(n) = named_number(args, name, line, column)? {
        return Ok(n);
    }
    if let Some(v) = positional(args, index) {
        return v.as_number(line, column);
    }
    Ok(default)
}

fn arg_bool(
    args: &[(Option<String>, Value)],
    name: &str,
    default: bool,
    line: usize,
    column: usize,
) -> CadResult<bool> {
    for (n, v) in args {
        if n.as_deref() == Some(name) {
            return Ok(v.truthy());
        }
    }
    // OpenSCAD cube/cylinder center is the last positional in some calls; handled by callers.
    let _ = (line, column);
    Ok(default)
}

fn arg_vec3(
    args: &[(Option<String>, Value)],
    index: usize,
    name: &str,
    default: [f64; 3],
    line: usize,
    column: usize,
) -> CadResult<[f64; 3]> {
    for (n, v) in args {
        if n.as_deref() == Some(name) {
            return value_vec3(v, line, column);
        }
    }
    if let Some(v) = positional(args, index) {
        return value_vec3(v, line, column);
    }
    Ok(default)
}

fn value_vec3(v: &Value, line: usize, column: usize) -> CadResult<[f64; 3]> {
    match v {
        Value::Vector(items) if items.len() >= 3 => Ok([
            items[0].as_number(line, column)?,
            items[1].as_number(line, column)?,
            items[2].as_number(line, column)?,
        ]),
        Value::Vector(items) if items.len() == 2 => Ok([
            items[0].as_number(line, column)?,
            items[1].as_number(line, column)?,
            0.0,
        ]),
        Value::Number(n) => Ok([*n, *n, *n]),
        _ => Err(CadError::new("expected a 3-vector", line, column)),
    }
}

fn cube_size(args: &[(Option<String>, Value)], line: usize, column: usize) -> CadResult<[f64; 3]> {
    if let Some(v) = args.iter().find(|(n, _)| n.as_deref() == Some("size")) {
        return value_vec3(&v.1, line, column);
    }
    if let Some(v) = positional(args, 0) {
        return value_vec3(v, line, column);
    }
    Ok([1.0, 1.0, 1.0])
}

fn sphere_radius(
    args: &[(Option<String>, Value)],
    line: usize,
    column: usize,
) -> CadResult<f64> {
    if let Some(d) = named_number(args, "d", line, column)? {
        return Ok(d * 0.5);
    }
    if let Some(r) = named_number(args, "r", line, column)? {
        return Ok(r);
    }
    if let Some(v) = positional(args, 0) {
        return v.as_number(line, column);
    }
    Ok(1.0)
}

fn cylinder_dims(
    args: &[(Option<String>, Value)],
    line: usize,
    column: usize,
) -> CadResult<(f64, f64, f64, bool)> {
    let h = arg_num(args, 0, "h", 1.0, line, column)?;
    let mut r1 = named_number(args, "r1", line, column)?;
    let mut r2 = named_number(args, "r2", line, column)?;
    let r = named_number(args, "r", line, column)?;
    if let Some(d) = named_number(args, "d", line, column)? {
        r1 = Some(d * 0.5);
        r2 = Some(d * 0.5);
    }
    if let Some(d1) = named_number(args, "d1", line, column)? {
        r1 = Some(d1 * 0.5);
    }
    if let Some(d2) = named_number(args, "d2", line, column)? {
        r2 = Some(d2 * 0.5);
    }
    if r1.is_none() {
        if let Some(v) = positional(args, 1) {
            r1 = Some(v.as_number(line, column)?);
        }
    }
    if r2.is_none() {
        if let Some(v) = positional(args, 2) {
            r2 = Some(v.as_number(line, column)?);
        }
    }
    let r1 = r1.or(r).unwrap_or(1.0);
    let r2 = r2.or(r).unwrap_or(r1);
    let mut center = arg_bool(args, "center", false, line, column)?;
    // positional center is uncommon; accept a trailing bool-like number only if named absent
    if !args.iter().any(|(n, _)| n.as_deref() == Some("center")) {
        if let Some(Value::Bool(b)) = positional(args, 3) {
            center = *b;
        }
    }
    Ok((h, r1, r2, center))
}

fn profile_arg(
    args: &[(Option<String>, Value)],
    line: usize,
    column: usize,
) -> CadResult<Vec<[f64; 2]>> {
    let value = args
        .iter()
        .find(|(n, _)| n.as_deref() == Some("points") || n.is_none())
        .map(|(_, v)| v)
        .ok_or_else(|| CadError::new("revolve needs a points profile", line, column))?;
    match value {
        Value::Vector(rows) => {
            let mut pts = Vec::new();
            for row in rows {
                match row {
                    Value::Vector(xy) if xy.len() >= 2 => {
                        pts.push([
                            xy[0].as_number(line, column)?,
                            xy[1].as_number(line, column)?,
                        ]);
                    }
                    _ => {
                        return Err(CadError::new(
                            "profile points must be [radius, z] pairs",
                            line,
                            column,
                        ))
                    }
                }
            }
            Ok(pts)
        }
        _ => Err(CadError::new("profile must be a vector of points", line, column)),
    }
}

fn piston_from_args(
    args: &[(Option<String>, Value)],
    ev: &Evaluator,
    line: usize,
    column: usize,
) -> CadResult<PistonParams> {
    let mut p = PistonParams::mbd_86();
    let lookup_var = |name: &str| -> Option<f64> {
        ev.lookup(name).and_then(|v| v.as_number(1, 1).ok())
    };
    // Inherit matching script variables when the call omits them.
    macro_rules! inherit {
        ($field:ident, $name:expr) => {
            if let Some(v) = lookup_var($name) {
                p.$field = v;
            }
        };
    }
    inherit!(bore, "bore");
    inherit!(piston_od, "piston_od");
    inherit!(skirt_height, "skirt_height");
    inherit!(compression_height, "compression_height");
    inherit!(crown_thickness, "crown_thickness");
    inherit!(pin_bore, "pin_bore");
    inherit!(ring_width, "ring_width");
    inherit!(ring_depth, "ring_depth");
    inherit!(oil_ring_width, "oil_ring_width");
    inherit!(oil_ring_depth, "oil_ring_depth");
    inherit!(top_land, "top_land");
    inherit!(ring_land, "ring_land");
    inherit!(skirt_wall, "skirt_wall");
    inherit!(boss_diameter, "boss_diameter");
    inherit!(slipper_cutout, "slipper_cutout");
    inherit!(bowl_depth, "bowl_depth");
    inherit!(bowl_radius, "bowl_radius");
    inherit!(valve_relief_depth, "valve_relief_depth");
    inherit!(valve_relief_radius, "valve_relief_radius");
    inherit!(crown_chamfer, "crown_chamfer");
    if let Some(v) = lookup_var("ring_count") {
        p.ring_count = v.round() as i32;
    }
    let fn_override = ev.special_num("$fn", 0.0);
    if fn_override > 0.0 {
        p.fn_segments = fn_override;
    }

    let set_num = |p: &mut PistonParams, name: &str, value: f64| {
        match name {
            "bore" => p.bore = value,
            "piston_od" => p.piston_od = value,
            "skirt_height" => p.skirt_height = value,
            "compression_height" => p.compression_height = value,
            "crown_thickness" => p.crown_thickness = value,
            "pin_bore" => p.pin_bore = value,
            "ring_count" => p.ring_count = value.round() as i32,
            "ring_width" => p.ring_width = value,
            "ring_depth" => p.ring_depth = value,
            "oil_ring_width" => p.oil_ring_width = value,
            "oil_ring_depth" => p.oil_ring_depth = value,
            "top_land" => p.top_land = value,
            "ring_land" => p.ring_land = value,
            "skirt_wall" => p.skirt_wall = value,
            "boss_diameter" => p.boss_diameter = value,
            "slipper_cutout" => p.slipper_cutout = value,
            "bowl_depth" => p.bowl_depth = value,
            "bowl_radius" => p.bowl_radius = value,
            "valve_relief_depth" => p.valve_relief_depth = value,
            "valve_relief_radius" => p.valve_relief_radius = value,
            "crown_chamfer" => p.crown_chamfer = value,
            "$fn" | "fn" => p.fn_segments = value,
            _ => {}
        }
    };

    for (name, value) in args {
        if let Some(name) = name {
            set_num(&mut p, name, value.as_number(line, column)?);
        }
    }
    Ok(p)
}

fn value_to_json(v: &Value) -> Option<serde_json::Value> {
    match v {
        Value::Number(n) => Some(serde_json::json!(n)),
        Value::Bool(b) => Some(serde_json::json!(b)),
        Value::Vector(items) => {
            let mut arr = Vec::new();
            for item in items {
                arr.push(value_to_json(item)?);
            }
            Some(serde_json::Value::Array(arr))
        }
        _ => None,
    }
}
