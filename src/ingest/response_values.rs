//! Not a value the runtime's `render`, `redirect_to` and `head` answer: every action would pay for one (Rust clones the body), so only a call whose value a controller reads is followed by it.

use crate::app::App;
use crate::det::HashSet;
use crate::dialect::ControllerBodyItem;
use crate::expr::{Expr, ExprNode, Literal};
use crate::ident::Symbol;
use crate::span::Span;

pub(super) fn expand(app: &mut App) {
    let methods = |app: &App| -> HashSet<Symbol> { app.controllers.iter().flat_map(|c| c.actions()).map(|a| a.name.clone()).collect() };
    let mut walk = Walk { defined: methods(app), read: HashSet::default(), rewrite: false, method: Symbol::from(""), left: Vec::new() };
    loop {
        let before = walk.read.len();
        walk.controllers(app);
        if walk.read.len() == before {
            break;
        }
    }
    walk.rewrite = true;
    walk.controllers(app);
    for (span, call) in walk.left {
        super::prism::push(crate::lower::residue_diagnostic(
            "response_value",
            &call,
            span,
            "its value is read",
            format!("the value of `{call}` is read here, and the runtime answers nil where Rails answers a value"),
        ));
    }
}

enum Answer {
    Value(Expr),
    Unsaid,
}

struct Walk {
    defined: HashSet<Symbol>,
    read: HashSet<Symbol>,
    rewrite: bool,
    method: Symbol,
    left: Vec<(Span, String)>,
}

impl Walk {
    fn controllers(&mut self, app: &mut App) {
        for controller in &mut app.controllers {
            for item in &mut controller.body {
                if let ControllerBodyItem::Action { action, .. } = item {
                    self.method = action.name.clone();
                    let read = self.read.contains(&action.name);
                    self.visit(&mut action.body, read);
                }
            }
        }
    }

    fn all_read(&mut self, e: &mut Expr) {
        e.node.for_each_child_mut(&mut |c| self.visit(c, true));
    }

    fn visit(&mut self, e: &mut Expr, read: bool) {
        match &mut *e.node {
            ExprNode::Seq { exprs } => {
                let last = exprs.len().saturating_sub(1);
                for (i, x) in exprs.iter_mut().enumerate() {
                    self.visit(x, read && i == last);
                }
            }
            ExprNode::If { cond, then_branch, else_branch } => {
                self.visit(cond, true);
                self.visit(then_branch, read);
                self.visit(else_branch, read);
            }
            ExprNode::Case { scrutinee, arms } => {
                self.visit(scrutinee, true);
                for arm in arms {
                    arm.guard.iter_mut().for_each(|g| self.visit(g, true));
                    self.visit(&mut arm.body, read);
                }
            }
            ExprNode::CaseMatch { scrutinee, arms, else_body } => {
                self.visit(scrutinee, true);
                for arm in arms {
                    arm.guard.iter_mut().for_each(|(_, g)| self.visit(g, true));
                    self.visit(&mut arm.body, read);
                }
                else_body.iter_mut().for_each(|b| self.visit(b, read));
            }
            ExprNode::BeginRescue { body, rescues, else_branch, ensure, .. } => {
                self.visit(body, read && else_branch.is_none());
                rescues.iter_mut().for_each(|r| self.visit(&mut r.body, read));
                else_branch.iter_mut().for_each(|b| self.visit(b, read));
                ensure.iter_mut().for_each(|b| self.visit(b, false));
            }
            ExprNode::While { cond, body, .. } => {
                self.visit(cond, true);
                self.visit(body, false);
            }
            ExprNode::Lambda { body, .. } => self.visit(body, false),
            ExprNode::Return { value } => {
                let read = self.read.contains(&self.method);
                self.visit(value, read);
            }
            ExprNode::BoolOp { left, right, .. } => {
                // Not the call before `and return`, which `lower::and_return` already reads as true.
                let settled = matches!(&*right.node, ExprNode::Return { .. }) && self.response(left).is_some();
                self.visit(left, !settled);
                self.visit(right, read);
            }
            ExprNode::Super { .. } => {
                self.all_read(e);
                if read {
                    self.read.insert(self.method.clone());
                    if matches!(self.method.as_str(), "render" | "redirect_to" | "head") {
                        self.answer(e, Answer::Unsaid);
                    }
                }
            }
            ExprNode::Send { recv, method, args, block, .. } => {
                let on_self = recv.as_ref().is_none_or(|r| matches!(&*r.node, ExprNode::SelfRef));
                if on_self && method.as_str() == "respond_to" && !self.defined.contains(method)
                    && let Some(Expr { node, .. }) = block
                    && let ExprNode::Lambda { params, body, .. } = &mut **node
                    && let [format] = params.as_slice()
                {
                    let format = format.clone();
                    self.formats(body, &format, read);
                    return;
                }
                if on_self && read {
                    let sent = args.first().and_then(|a| match &*a.node {
                        ExprNode::Lit { value: Literal::Sym { value } } if matches!(method.as_str(), "send" | "__send__" | "public_send") => Some(value.clone()),
                        _ => None,
                    });
                    let called = sent.unwrap_or_else(|| method.clone());
                    if self.defined.contains(&called) {
                        self.read.insert(called);
                    }
                }
                recv.iter_mut().chain(args).for_each(|a| self.visit(a, true));
                block.iter_mut().for_each(|b| self.visit(b, false));
                if read && let Some(answer) = self.response(e) {
                    self.answer(e, answer);
                }
            }
            _ => self.all_read(e),
        }
    }

    fn formats(&mut self, body: &mut Expr, format: &Symbol, read: bool) {
        match &mut *body.node {
            ExprNode::Seq { exprs } => exprs.iter_mut().for_each(|x| self.formats(x, format, read)),
            ExprNode::If { cond, then_branch, else_branch } => {
                self.visit(cond, true);
                self.formats(then_branch, format, read);
                self.formats(else_branch, format, read);
            }
            ExprNode::Send { recv: Some(r), args, block: Some(block), .. }
                if matches!(&*r.node, ExprNode::Var { name, .. } if name == format) =>
            {
                args.iter_mut().for_each(|a| self.visit(a, true));
                match &mut *block.node {
                    ExprNode::Lambda { body, .. } => self.visit(body, read),
                    _ => self.visit(block, true),
                }
            }
            _ => self.visit(body, false),
        }
    }

    fn answer(&mut self, e: &mut Expr, answer: Answer) {
        if !self.rewrite {
            return;
        }
        match answer {
            Answer::Value(value) => {
                let span = e.span;
                let call = std::mem::replace(e, Expr::new(span, ExprNode::Seq { exprs: Vec::new() }));
                *e = Expr::new(span, ExprNode::Seq { exprs: vec![call, value] });
            }
            Answer::Unsaid => {
                let call = match &*e.node {
                    ExprNode::Send { method, .. } => method.as_str().to_string(),
                    _ => "super".to_string(),
                };
                self.left.push((e.span, call));
            }
        }
    }

    fn response(&self, e: &Expr) -> Option<Answer> {
        let ExprNode::Send { recv, method, args, block: None, .. } = &*e.node else { return None };
        if !recv.as_ref().is_none_or(|r| matches!(&*r.node, ExprNode::SelfRef)) || self.defined.contains(method) {
            return None;
        }
        let value = |node| Answer::Value(Expr::new(Span::synthetic(), node));
        match method.as_str() {
            "render" => Some(value(ExprNode::Send {
                recv: Some(Expr::new(Span::synthetic(), ExprNode::SelfRef)),
                method: Symbol::from("__rh_response_body"),
                args: Vec::new(),
                block: None,
                parenthesized: false,
            })),
            "head" => Some(value(ExprNode::Lit { value: Literal::Bool { value: true } })),
            "redirect_to" | "redirect_back" | "redirect_back_or_to" => Some(match redirect_status(args) {
                Some(code) => value(ExprNode::Lit { value: Literal::Int { value: code } }),
                None => Answer::Unsaid,
            }),
            "send_file" | "send_data" | "default_render" => Some(Answer::Unsaid),
            _ => None,
        }
    }
}

// Not `self.status`: an app's own `status` action would answer it.
fn redirect_status(args: &[Expr]) -> Option<i64> {
    let mut code = 302;
    for (i, arg) in args.iter().enumerate() {
        match &*arg.node {
            ExprNode::Hash { entries, .. } => {
                for (key, value) in entries {
                    match &*key.node {
                        ExprNode::Lit { value: Literal::Sym { value: key } } if key.as_str() == "status" => match &*value.node {
                            ExprNode::Lit { value: Literal::Int { value } } => code = *value,
                            ExprNode::Lit { value: Literal::Sym { value } } => {
                                code = i64::from(crate::lower::status_literal::status_sym_code(value.as_str())?);
                            }
                            _ => return None,
                        },
                        ExprNode::Lit { .. } => {}
                        _ => return None,
                    }
                }
            }
            _ if i > 0 => return None,
            ExprNode::Splat { .. } | ExprNode::KeywordSplat { .. } => return None,
            _ => {}
        }
    }
    Some(code)
}
