//! Admit `symbol:` images the shared CPU painter draws without pictures.
//!
//! An image is admitted when every source it can show is provably a portable
//! symbol whose outline the shared Fluent resolver builds (`exact_vector::symbol::fluent_outline`): a
//! literal, or a two-way choice between literals.
//! Any other image still needs the picture preview.
use crate::vocab::{PropId, StyleId};
use exact_plan::bytecode::{Instruction, instructions};
use exact_plan::{BindingKind, NodesRow, Opcode, Plan, StrId};

const UNSUPPORTED: &str = "Windows preview cannot display Image";

/// Ok when every source `node` (an Image) can show is a symbol the painter draws.
pub fn admit(plan: &Plan, node: &NodesRow) -> Result<(), String> {
    let mut source = None;
    for binding in node.bindings.iter().map(|id| plan.binding(id)) {
        match binding.kind {
            BindingKind::Prop if binding.id == PropId::ImageSource as u16 => {
                if source.replace(binding.expr).is_some() {
                    return Err(UNSUPPORTED.into());
                }
            }
            BindingKind::Style
                if binding.id == StyleId::Rotate as u16
                    || binding.id == StyleId::RotateAxis as u16 =>
            {
                planar(plan, binding.expr)?;
            }
            _ => (),
        }
    }
    let source = source.ok_or(UNSUPPORTED)?;
    plan.check_code(source).map_err(|_| UNSUPPORTED)?;
    let code = plan.code_at(source);
    let ops = instructions(&code)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| UNSUPPORTED)?;
    for name in sources(plan, &ops).ok_or_else(|| {
        format!("{UNSUPPORTED} from a computed source other than a choice of literal symbols")
    })? {
        let Some(role) = name.strip_prefix("symbol:") else {
            return Err(UNSUPPORTED.into());
        };
        exact_vector::symbol::fluent_outline_result(role)
            .map_err(|e| format!("Windows preview cannot display {name}: {e}"))?;
    }
    Ok(())
}

/// True when the plan turns something and every turn is a literal planar
/// `rotate` on an admitted symbol image: the one turn this painter applies.
/// Anything else stays refused by the shared tables.
pub fn turns_only_symbols(plan: &Plan) -> bool {
    let mut any = false;
    for node in plan.nodes.iter() {
        let turns = node.bindings.iter().map(|id| plan.binding(id)).any(|b| {
            b.kind == BindingKind::Style
                && (b.id == StyleId::Rotate as u16 || b.id == StyleId::RotateAxis as u16)
        });
        if turns {
            let image = node.node_type == crate::vocab::NodeType::Image as u8;
            if !image || admit(plan, &node).is_err() {
                return false;
            }
            any = true;
        }
    }
    any
}

/// A literal turn about the z axis, the one turn the painter applies to a symbol.
fn planar(plan: &Plan, expr: exact_plan::Code) -> Result<(), String> {
    let code = plan.code_at(expr);
    let ops = instructions(&code)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| UNSUPPORTED)?;
    plan.check_code(expr).map_err(|_| UNSUPPORTED)?;
    let turn = match ops.as_slice() {
        [s, r]
            if s.op == Opcode::Str
                && r.op == Opcode::Return
                && (s.args[0] as usize) < plan.strings.len() =>
        {
            exact_schema::rotation::parse(plan.str(StrId(s.args[0] as u32)))
        }
        [n, r] if n.op == Opcode::Number && r.op == Opcode::Return => {
            let degrees = n.number as f32;
            (n.number.is_finite() && degrees.is_finite()).then_some(([0., 0., 1.], degrees))
        }
        _ => None,
    };
    turn.and_then(crate::presentation::planar_degrees)
        .filter(|degrees| degrees.is_finite())
        .map(drop)
        .ok_or_else(|| {
            "Windows preview turns symbol images only by a literal planar rotation".into()
        })
}

/// The strings an image source evaluates to, when that is provably a literal
/// or `condition ? "a" : "b"` with no jump inside the condition.
fn sources<'p>(plan: &'p Plan, ops: &[Instruction]) -> Option<[&'p str; 2]> {
    use Opcode::{Filter, Jump, JumpIfFalse, JumpIfNone, Map, Return, Str};
    let text = |op: &Instruction| {
        (op.args[0] < plan.strings.len() as u64).then(|| plan.str(StrId(op.args[0] as u32)))
    };
    match ops {
        [s, r] if s.op == Str && r.op == Return => {
            let s = text(s)?;
            Some([s; 2])
        }
        // Plan::check_code verifies forward jumps to instruction boundaries,
        // but not which literal a branch returns. Require the two destinations
        // that return exactly these literals.
        [condition @ .., branch, a, jump, b, r]
            if !condition.is_empty()
                && condition.iter().all(|o| {
                    !matches!(
                        o.op,
                        Jump | JumpIfFalse | JumpIfNone | Map | Filter | Return
                    )
                })
                && branch.op == JumpIfFalse
                && a.op == Str
                && jump.op == Jump
                && b.op == Str
                && r.op == Return
                && branch.args[0] == b.pc as u64
                && jump.args[0] == r.pc as u64 =>
        {
            Some([text(a)?, text(b)?])
        }
        _ => None,
    }
}
