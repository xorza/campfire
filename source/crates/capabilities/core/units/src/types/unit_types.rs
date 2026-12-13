use std::collections::BTreeMap;
use std::sync::Arc;

use campfire_common::DeclaredName;
use campfire_declarations::{BookAt, BookCx, BookError, BookPlace, ById, Fact, Section};
use campfire_names::TagNames;
use campfire_script::StateSchema;
use campfire_values::{
    EngineTag, NameId, NameTable, Names, NamesError, Scalar, Tag, TagProperties, TagSet, UnitType,
};

use crate::bodies::body_form::BodyForm;
use crate::error::TypesError;
use crate::kind::avatar::Avatar;
use crate::map::layer::Layer;
use crate::state::unit_state_book::UnitStateBook;
use crate::types::declared_tags::DeclaredTags;
use crate::types::tag_book::TagBook;
use crate::types::tag_data::{ModeTagsData, TagData};
use crate::types::type_origin_book::{TypeOrigin, TypeOriginBook};
use crate::types::unit_type_book::UnitTypeBook;
use crate::types::unit_type_core::UnitTypeCore;

/// The unit types a match loads from its packages, and the tags they and the mode name, until
/// `finish` makes the four books of them.
#[derive(Debug)]
pub struct UnitTypes {
    /// The name of each tag, by tag: the engine's, then the match's.
    tags: TagNames,
    /// The engine's tags, the first of `tags`.
    engine: Vec<EngineTag>,
    /// Each type's own tags, by type.
    type_tags: Vec<TagSet>,
    /// The name of each type in its scope, by type.
    types: Arc<Names<UnitType>>,
    /// Each type's package and its name there, by type.
    origins: TypeOriginBook,
    /// Each type's params, one run per type, in the order of the types.
    params: Arc<NameTable<Scalar>>,
    /// Each type's script state, a schema per type, in the order of the types.
    states: Vec<StateSchema>,
}

/// The books of a match's unit types, which `UnitTypes::finish` makes.
#[derive(Debug)]
pub struct UnitTypeBooks {
    pub types: UnitTypeBook,
    pub tags: TagBook,
    pub origins: TypeOriginBook,
    pub states: UnitStateBook,
}

impl Fact for UnitTypes {}

/// No tag and no type.
impl Default for UnitTypes {
    fn default() -> Self {
        Self::new(&[])
    }
}

impl UnitTypes {
    /// The engine's tags `engine` at their places, as the release lists them, and no type.
    pub fn new(engine: &[EngineTag]) -> Self {
        Self {
            tags: TagNames::new(engine),
            engine: engine.to_vec(),
            type_tags: Vec::new(),
            types: Arc::default(),
            origins: TypeOriginBook::default(),
            params: Arc::default(),
            states: Vec::new(),
        }
    }

    /// The tags of `data`, each new one declared.
    fn tags_of(&mut self, data: &UnitTypeCore) -> Result<TagSet, TypesError> {
        let mut tags = TagSet::NONE;
        for name in &data.tags {
            tags = tags.with(self.declare(name.as_str())?);
        }
        Ok(tags)
    }

    /// Adds the type `unit_type`, the next its names number, of `tags`, `origin` and `data`.
    fn add(&mut self, unit_type: UnitType, tags: TagSet, origin: TypeOrigin, data: &UnitTypeCore) {
        debug_assert_eq!(
            unit_type.index(),
            self.states.len(),
            "the types load in order"
        );
        let params = data
            .params
            .iter()
            .map(|(name, &value)| (name.as_str(), value));
        let params_table = Arc::get_mut(&mut self.params);
        let params_table = params_table.expect("the types' params grow before they are shared");
        let run = params_table.push(params);
        debug_assert_eq!(run, unit_type.index(), "one run of params per type");
        let fields = data.state.iter();
        let fields = fields.map(|(name, field)| (name.as_str(), field.audience, &field.decl));
        self.states.push(StateSchema::new(fields));
        self.type_tags.push(tags);
        self.origins.push(origin);
    }

    /// The tag `name`, which joins the match's tags if it is new; an error past the most tags a
    /// match holds.
    pub fn declare(&mut self, name: &str) -> Result<Tag, TypesError> {
        if let Some(tag) = self.tags.named(name) {
            return Ok(tag);
        }
        self.tags
            .names_mut()
            .try_add(name)
            .map_err(|error| match error {
                NamesError::Full => TypesError::TooManyTags,
                NamesError::Repeated => unreachable!("the match names no tag {name} yet"),
            })
    }

    /// Gives `unit_type` the tag `tag` too, as the engine tags a type by its sections.
    pub fn give_tag(&mut self, unit_type: UnitType, tag: Tag) {
        let tags = &mut self.type_tags[unit_type.index()];
        *tags = tags.with(tag);
    }

    /// Tags with `tag` each unit type of the build `cx` whose data holds the section `S`, as a
    /// module tags the units of its kind.
    pub fn tag_section<S: Section>(&mut self, cx: &BookCx<'_>, tag: Tag) {
        for unit in cx.types() {
            if unit.data.section::<S>().is_some() {
                self.give_tag(unit.unit_type, tag);
            }
        }
    }

    /// Tags each unit type of `bodies`, each by the body it has, if any, with the name of the
    /// layer it moves on, when `layers` names that layer: the first with no body.
    pub fn tag_layers(
        &mut self,
        layers: &Names<Layer>,
        bodies: impl IntoIterator<Item = (UnitType, Option<BodyForm>)>,
    ) {
        for (unit_type, body) in bodies {
            let layer = body.map_or(Layer::FIRST, BodyForm::layer);
            if let Some(name) = layers.name(layer) {
                let tag = self
                    .tags
                    .named(name)
                    .expect("the match declared every tag its packages name");
                self.give_tag(unit_type, tag);
            }
        }
    }

    /// The types' names, each in its scope.
    pub const fn types(&self) -> &Arc<Names<UnitType>> {
        &self.types
    }

    /// The tags' names, the engine's then the match's, as a filter reads them.
    pub const fn tags(&self) -> &TagNames {
        &self.tags
    }

    /// The names of the match's unit types, which the load resolves them by.
    pub(crate) fn type_names(cx: &BookCx<'_>) -> Result<Arc<Names<UnitType>>, BookError> {
        Ok(Arc::clone(cx.fact::<Self>()?.types()))
    }

    /// The names of the match's tags, which the load resolves them by.
    pub(crate) fn tag_names(cx: &BookCx<'_>) -> Result<Arc<Names<Tag>>, BookError> {
        Ok(Arc::clone(cx.fact::<Self>()?.tags().names()))
    }

    /// The match's unit types and tags: the release's engine tags, then every tag the packages
    /// name, then each package's types, numbered by `cx`'s table, which they share, an avatar's
    /// tagged `avatar`; an error for a type its scope names already, or past the most types or
    /// tags a match holds.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let source = cx.source();
        let fail = |error| BookAt::mode(BookPlace::Types).rule(error);
        let mut types = Self::new(source.engine_tags);
        for name in cx.fact::<DeclaredTags>()?.of_packages(source.engine_tags) {
            types.declare(name.as_str()).map_err(fail)?;
        }
        if let Some(refusal) = cx.type_refusal() {
            return Err(fail(TypesError::of_names(refusal.error, &refusal.name)));
        }
        types.types = Arc::clone(cx.type_names());
        for unit in cx.types() {
            let core = UnitTypeCore::from(unit.data);
            let tags = types.tags_of(&core).map_err(fail)?;
            let origin = TypeOrigin {
                package: unit.package,
                name: unit.name.into(),
            };
            types.add(unit.unit_type, tags, origin, &core);
            if unit.is_avatar() {
                types.give_tag(unit.unit_type, Avatar::TAG.tag());
            }
        }
        Ok(types)
    }

    /// Tags each unit type that stands with the name of the layer its body moves on, as the
    /// mode's layers name them: the first with no body.
    pub fn tag_bodies(&mut self, cx: &BookCx<'_>) -> Result<(), BookError> {
        let Some(layers) = cx.names_if::<Layer>()? else {
            return Ok(());
        };
        let bodies = cx.book::<ById<UnitType, BodyForm>>()?;
        let standing = cx.standing().map(|unit| unit.unit_type);
        let bodies = standing.map(|unit_type| (unit_type, bodies.get(unit_type).copied()));
        self.tag_layers(layers, bodies);
        Ok(())
    }

    /// The book of the match's unit types and tags, as their draft holds them.
    pub fn build_type_book(cx: &BookCx<'_>) -> Result<UnitTypeBook, BookError> {
        Ok(cx.fact::<Self>()?.type_book())
    }

    /// The book of the match's unit types' origins.
    pub fn build_origin_book(cx: &BookCx<'_>) -> Result<TypeOriginBook, BookError> {
        Ok(cx.fact::<Self>()?.origin_book())
    }

    /// The book of the match's unit types' state fields.
    pub fn build_state_book(cx: &BookCx<'_>) -> Result<UnitStateBook, BookError> {
        Ok(cx.fact::<Self>()?.state_book())
    }

    /// The book of the match's tags, each with the effects the mode's `[tags]` gives it.
    pub fn build_tag_book(cx: &BookCx<'_>) -> Result<TagBook, BookError> {
        let none = BTreeMap::new();
        let data = cx.mode_section::<ModeTagsData>();
        let data = data.map_or(&none, |data| &data.0);
        Ok(cx.fact::<Self>()?.tag_book(data))
    }

    /// The book of the types' names and params.
    pub fn type_book(&self) -> UnitTypeBook {
        UnitTypeBook::new(
            self.tags.clone(),
            Arc::clone(&self.types),
            Arc::clone(&self.params),
        )
    }

    /// The book of the types' tags, each with the effects `data` gives it by name beside an engine
    /// tag's own. A tag neither names has no effect.
    pub fn tag_book(&self, data: &BTreeMap<DeclaredName, TagData>) -> TagBook {
        let tags = self.tags.names().iter().map(|(tag, name)| {
            let engine = self
                .engine
                .get(tag.index())
                .map_or(TagProperties::NONE, |tag| tag.properties());
            let Some(data) = data.get(name) else {
                return (engine, TagSet::NONE);
            };
            let immune = data.immune.iter().map(|name| {
                self.tags
                    .named(name.as_str())
                    .expect("the match declared every tag the mode names")
            });
            (engine.union(data.properties()), immune.collect())
        });
        let effects: Vec<_> = tags.collect();
        let types = self.type_tags.iter().enumerate().map(|(at, &tags)| {
            (
                UnitType::new(u16::try_from(at).expect("types fit u16")),
                tags,
            )
        });
        TagBook::new(self.engine.len(), effects, types)
    }

    pub fn origin_book(&self) -> TypeOriginBook {
        self.origins.clone()
    }

    /// The book of the types' state fields.
    pub fn state_book(&self) -> UnitStateBook {
        self.states.iter().cloned().collect()
    }

    /// The books of the types: their names and params, their tags, each with the effects `data`
    /// gives it by name beside an engine tag's own, their origins and their state fields. A tag
    /// neither names has no effect.
    pub fn finish(self, data: &BTreeMap<DeclaredName, TagData>) -> UnitTypeBooks {
        UnitTypeBooks {
            tags: self.tag_book(data),
            states: self.state_book(),
            origins: self.origins,
            types: UnitTypeBook::new(self.tags, self.types, self.params),
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::sync::Arc;

    use campfire_declarations::BuiltBooks;
    use campfire_names::MatchNames;
    use campfire_values::{TypeScope, UnitType};

    use crate::error::TypesError;
    use crate::types::tag_book::TagBook;
    use crate::types::type_origin_book::TypeOrigin;
    use crate::types::unit_type_book::UnitTypeBook;
    use crate::types::unit_type_core::UnitTypeCore;
    use crate::types::unit_types::UnitTypes;

    impl UnitTypes {
        /// Loads `data` as the type of `scope` that `origin` names: its tags join the match's, and its
        /// params are kept for `unit.params`; an error for a type its scope names already, or past the
        /// most types or tags a match holds.
        pub fn load(
            &mut self,
            scope: TypeScope,
            origin: TypeOrigin,
            data: &UnitTypeCore,
        ) -> Result<UnitType, TypesError> {
            let tags = self.tags_of(data)?;
            let added = Arc::make_mut(&mut self.types).try_add((scope, &*origin.name));
            let unit_type = match added {
                Ok(unit_type) => unit_type,
                Err(error) => return Err(TypesError::of_names(error, &origin.name)),
            };
            self.add(unit_type, tags, origin, data);
            Ok(unit_type)
        }

        /// Copies the tables its book shares, so a test changes the types of a match built before
        /// it.
        pub(crate) fn unshare(&mut self) {
            Arc::make_mut(&mut self.types);
            Arc::make_mut(&mut self.params);
            self.tags.unshare();
        }

        /// The book of the names and params of the types and tags so far, which keeps them, so a
        /// test loads more of them one at a time.
        pub(crate) fn into_book(self) -> UnitTypeBook {
            let book = UnitTypeBook::new(
                self.tags.clone(),
                Arc::clone(&self.types),
                Arc::clone(&self.params),
            );
            book.loading(self)
        }

        /// Puts them in `built` in place of the books a match's sealed types give: their book,
        /// open for a test to load its types into, and so no tag yet, as their seal gives them;
        /// and their names in `names`, the build's.
        pub fn open_in(self, built: &mut BuiltBooks, names: &mut MatchNames) {
            built
                .take::<UnitTypeBook>()
                .expect("the core declares the unit types");
            built.take::<TagBook>().expect("the core declares the tags");
            let book = self.into_book();
            book.name_in(names);
            built.add(book);
            built.add(TagBook::new(0, [], []));
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_values::{NameId, PackageIndex, TypeScope};

    use crate::types::type_origin_book::TypeOrigin;
    use crate::types::unit_type_core::UnitTypeCore;
    use crate::types::unit_types::UnitTypes;

    fn origin(name: &str) -> TypeOrigin {
        TypeOrigin {
            package: PackageIndex::MODE,
            name: name.into(),
        }
    }

    #[test]
    #[should_panic(expected = "the types' params grow before they are shared")]
    fn a_type_does_not_load_into_params_a_book_shares() {
        let mut types = UnitTypes::default();
        let _book = types.type_book();
        let core = UnitTypeCore::default();
        types.load(TypeScope::Mode, origin("tank"), &core).unwrap();
    }

    #[test]
    fn a_test_loads_a_type_into_a_built_match_once_it_copies_the_shared_tables() {
        let mut types = UnitTypes::default();
        let book = types.type_book();
        types.unshare();
        let core = UnitTypeCore::default();
        let tank = types.load(TypeScope::Mode, origin("tank"), &core).unwrap();
        assert_eq!(tank.index(), 0);
        assert_eq!(book.count(), 0);
        assert_eq!(types.type_book().count(), 1);
    }
}
