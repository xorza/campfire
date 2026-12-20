use rhai::{
    Array, Dynamic, Engine, EvalAltResult, FuncRegistration, INT, ImmutableString,
    NativeCallContext, Variant,
};

use crate::script_host::call_meter::CallMeter;

type Checked<T> = Result<T, Box<EvalAltResult>>;

/// `contains`, which `in` calls, and `index_of` of an array for an integer or a text: an element of
/// the value's type compares natively and any other through the scripts' `==`, as Rhai's own
/// compare each, and a step is charged for each element visited
/// (02-engine-core.md, An array finds a number or a text natively; 02-engine-core.md, A list costs
/// a step a row).
#[derive(Debug)]
pub(crate) struct ArraySearch;

impl ArraySearch {
    pub(crate) fn register(engine: &mut Engine, meter: &CallMeter) {
        Self::register_of::<INT>(engine, meter);
        Self::register_of::<ImmutableString>(engine, meter);
    }

    fn register_of<T: Variant + Clone + PartialEq>(engine: &mut Engine, meter: &CallMeter) {
        let charged = meter.clone();
        FuncRegistration::new("contains")
            .with_purity(true)
            .register_into_engine(
                engine,
                move |ctx: NativeCallContext<'_>, array: &mut Array, value: T| -> Checked<bool> {
                    Ok(Self::find(&ctx, array, &value, &charged)?.is_some())
                },
            );
        let charged = meter.clone();
        FuncRegistration::new("index_of")
            .with_purity(true)
            .register_into_engine(
                engine,
                move |ctx: NativeCallContext<'_>, array: &mut Array, value: T| -> Checked<INT> {
                    let at = Self::find(&ctx, array, &value, &charged)?;
                    Ok(at.map_or(-1, |at| {
                        INT::try_from(at).expect("an array's place is an integer")
                    }))
                },
            );
    }

    /// The place of the first of `array`'s elements that equals `value`, charging `meter` a step
    /// for each element visited.
    fn find<T: Variant + Clone + PartialEq>(
        ctx: &NativeCallContext<'_>,
        array: &mut Array,
        value: &T,
        meter: &CallMeter,
    ) -> Checked<Option<usize>> {
        let mut visited = 0;
        let mut found = None;
        for (at, item) in array.iter_mut().enumerate() {
            visited += 1;
            if Self::equals(ctx, item, value)? {
                found = Some(at);
                break;
            }
        }
        meter.charge(visited);
        Ok(found)
    }

    /// Whether `item` equals `value`: natively when it is a `T`, else by the scripts' `==`, false
    /// where none compares the two types, as Rhai's own search takes it.
    fn equals<T: Variant + Clone + PartialEq>(
        ctx: &NativeCallContext<'_>,
        item: &mut Dynamic,
        value: &T,
    ) -> Checked<bool> {
        if let Some(item) = item.read_lock::<T>() {
            return Ok(*item == *value);
        }
        let mut value = Dynamic::from(value.clone());
        match ctx.call_native_fn_raw("==", true, &mut [item, &mut value]) {
            Ok(equal) => Ok(equal.as_bool().unwrap_or(false)),
            Err(error) => match *error {
                EvalAltResult::ErrorFunctionNotFound(ref signature, ..)
                    if signature.starts_with("==") =>
                {
                    Ok(false)
                }
                _ => Err(error),
            },
        }
    }
}
