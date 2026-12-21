//! The script runtime under every capability: the Rhai host, the script API and its registry,
//! the one `ctx` every call goes through, the batch every call runs in, its budgets and
//! failures, script state, and the script view the modules fill.

// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]

mod script_host;
mod scripts;

pub use crate::script_host::budget::Budget;
pub use crate::script_host::error::{CompileError, NumError, Raised, ScriptError};
pub use crate::script_host::script_prints::{PrintKind, ScriptPrint, ScriptPrints};
pub use crate::script_host::{ScriptHost, ScriptId};
pub use crate::scripts::api_holder::{ApiHolder, ScriptHandle};
pub use crate::scripts::api_version::ApiVersion;
pub use crate::scripts::applies::Applies;
pub use crate::scripts::arg_ctx::ArgCtx;
pub use crate::scripts::budget_of::BudgetOf;
pub use crate::scripts::budget_setup::BudgetSetup;
pub use crate::scripts::call_extension::{CallExtension, CallParams, Commit};
pub use crate::scripts::call_start::{
    ActionCast, CallStart, CastCall, DrawsFrom, ModeScriptCall, ModifierCall, Purity, RoleCall,
    Spent,
};
pub use crate::scripts::capability_refusal::CapabilityRefusal;
pub use crate::scripts::core_api::CoreApi;
pub use crate::scripts::ctx::{Ctx, Params};
pub use crate::scripts::ctx_fn::{CtxFn, Fallible, GetFn, MethodFn, Plain, WithCtx, WithoutCtx};
pub use crate::scripts::data_section::DataSection;
pub use crate::scripts::data_table::DataTable;
pub use crate::scripts::data_tree::{DataNode, DataTree};
pub use crate::scripts::error::{
    ApiError, CallError, Checked, CtxMisuse, FailureKind, ParamProblem, Refusal,
};
pub use crate::scripts::event_phase::EventPhase;
pub use crate::scripts::frame::Frame;
pub use crate::scripts::frame::effects::{Effect, EffectKind};
pub use crate::scripts::given_names::{GivenNames, NameShape};
pub use crate::scripts::handle_holds::HandleHolds;
pub use crate::scripts::hook::{Hook, HookAnswer, HookDecl};
pub use crate::scripts::hook_set::HookSet;
pub use crate::scripts::id_name::{IdName, MaybeName};
pub use crate::scripts::id_names::IdNames;
pub use crate::scripts::member_decl::{ArgKinds, MemberDecl};
pub use crate::scripts::member_kind::MemberKind;
pub use crate::scripts::mode_events::{ListedScript, ModeAnswer, ModeEvents};
pub use crate::scripts::mode_scripts::{ListPlace, ModeScripts};
pub use crate::scripts::pending_calls::PendingCalls;
pub use crate::scripts::planned_capability::PlannedCapability;
pub use crate::scripts::player_handle::PlayerHandle;
pub use crate::scripts::role_set::RoleSet;
pub use crate::scripts::script_api::ScriptApi;
pub use crate::scripts::script_api::api_builder::ApiBuilder;
pub use crate::scripts::script_api::api_member::{ApiMember, FormOutput, FormTypes};
pub use crate::scripts::script_api::data_field::DataField;
pub use crate::scripts::script_api::enum_record::EnumRecord;
pub use crate::scripts::script_api::hook_status::HookStatus;
pub use crate::scripts::script_api::tag_property_status::TagPropertyStatus;
pub use crate::scripts::script_arg::{ScriptArg, TextArg};
pub use crate::scripts::script_args::ScriptArgs;
pub use crate::scripts::script_batch::{Answered, ScriptBatch};
pub use crate::scripts::script_budgets::ScriptBudgets;
pub use crate::scripts::script_call::ScriptCall;
pub use crate::scripts::script_cut::ScriptCut;
pub use crate::scripts::script_facts::{
    ComparedName, CtxUse, EnumPath, EnumString, MemberUse, ScriptFacts, ScriptFunction, ScriptName,
};
pub use crate::scripts::script_failures::{FailureText, ScriptFailure, ScriptFailures};
pub use crate::scripts::script_lasting::ScriptLasting;
pub use crate::scripts::script_limits::{LimitsError, ScriptLimits, ScriptLimitsData};
pub use crate::scripts::script_memory::{MemoryRefusal, ScriptMemory};
pub use crate::scripts::script_num::ScriptNum;
pub use crate::scripts::script_position::ScriptPosition;
pub use crate::scripts::script_role::{ParamScope, ScriptRole};
pub use crate::scripts::script_text::ScriptText;
pub use crate::scripts::script_ticks::ScriptTicks;
pub use crate::scripts::script_uses::{AppliedModifier, ScriptUse, ScriptUses};
pub use crate::scripts::script_value::script_list::ScriptList;
pub use crate::scripts::script_value::script_map::ScriptMap;
pub use crate::scripts::script_value::{ScriptType, ScriptValue};
pub use crate::scripts::script_wait::ScriptWait;
pub use crate::scripts::script_window::ScriptWindow;
pub use crate::scripts::script_work::{ScriptOperations, ScriptWork};
pub use crate::scripts::scripts_world::ScriptsWorld;
pub use crate::scripts::state_buffer::StateBuffer;
pub use crate::scripts::state_decl::state_field_decl::{Audience, StateFieldDecl};
pub use crate::scripts::state_decl::state_schema::{StateField, StatePlace, StateSchema};
pub use crate::scripts::state_decl::{StateDecl, StateDeclError, StateDefault};
pub use crate::scripts::state_type::StateType;
pub use crate::scripts::state_value::StateValue;
pub use crate::scripts::status::Status;
pub use crate::scripts::view::View;
pub use crate::scripts::view::kept_rows::{AnyKeptRows, ColumnRows, KeptRows, RunMove};
pub use crate::scripts::view::listing::Listing;
pub use crate::scripts::view::living_unit::LivingUnit;
pub use crate::scripts::view::near_query::NearQuery;
pub use crate::scripts::view::row_fill::RowFill;
pub use crate::scripts::view::row_reads::RowReads;
pub use crate::scripts::view::unit::{Unit, UnitAt};
pub use crate::scripts::view::unit_row::UnitRow;
pub use crate::scripts::view::view_column::{ViewColumn, ViewColumns};
pub use crate::scripts::view::view_names::ViewNames;
pub use crate::scripts::view::view_rows::{ReadOf, ViewRows};
pub use crate::scripts::view_api::ViewApi;

#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::script_host::error::internals::Undefined;
    pub use crate::script_host::internals::BoundFunction;
    pub use crate::scripts::script_failures::internals::FailedCall;
    #[expect(
        clippy::module_name_repetitions,
        reason = "a module's world trait for tests and benches is `<Module>WorldInternals` (AGENTS.md)"
    )]
    pub use crate::scripts::scripts_world::internals::ScriptsWorldInternals;
}

#[cfg(feature = "internals")]
pub mod bench {
    use criterion::Criterion;

    use crate::{script_host, scripts};

    /// Runs each bench of the crate whose id criterion's filter takes.
    pub fn run(c: &mut Criterion) {
        script_host::bench::script(c);
        scripts::bench::ctx(c);
    }
}
