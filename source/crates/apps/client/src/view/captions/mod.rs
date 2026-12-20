//! The caption the mode's scripts show every player (03-game-scripting.md, A caption is the
//! match's).

use std::num::{NonZeroU32, NonZeroU128, NonZeroUsize};
use std::time::Duration;

use bevy::app::{App, Plugin, Startup, Update};
use bevy::camera::visibility::Visibility;
use bevy::color::{Alpha, Color};
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut, Ref};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::{Message, MessageWriter};
use bevy::ecs::query::{Allow, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::text::{LineBreak, TextColor, TextFont, TextLayout};
use bevy::time::Time;
use bevy::ui::widget::{Text, TextShadow};
use bevy::ui::{BackgroundColor, FlexDirection, Node, PositionType, Val};
use campfire_client_files::CaptionLook;
use campfire_mode::{MatchCaption, MatchCues};
use campfire_package::ShownText;
use campfire_sim::{MatchRate, SimTick, Unpredicted};
use campfire_values::NameId;

use crate::client_packages::ClientPackages;
use crate::ui_style::set_text;
use crate::view::float_num::FloatNum;
use crate::view::match_hud::MatchHud;
use crate::view::view_clock::ViewClock;
use crate::view::view_systems::ViewSystems;

/// Shows the match's caption by the HUD's look, as `InGameUI::militarySubtitle` shows one: typed a
/// letter at a time from when the client first holds it, as the client sees it a while after the
/// server set it, then whole until its end, then fading.
#[derive(Debug)]
pub(crate) struct CaptionsPlugin;

/// A letter of a caption came, which the sounds play the sound of.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CaptionTyped;

/// The caption shown: its look, the column's lines from the top, and the caption, none once it
/// faded out.
#[derive(Resource, Debug)]
struct ShownCaption {
    look: CaptionLook,
    lines: Box<[CaptionRow]>,
    caption: Option<TypedCaption>,
}

/// The match's one entity, by its cues, with its caption, none before the first.
type MatchCaptions<'w, 's> = Query<
    'w,
    's,
    (Ref<'static, MatchCues>, Option<Ref<'static, MatchCaption>>),
    Allow<Unpredicted>,
>;

/// A line of the column: the row, its text, and the block that stands where its next letter comes.
#[derive(Debug, Clone, Copy)]
struct CaptionRow {
    text: Entity,
    block: Entity,
}

/// A caption as it types: its lines, how long a letter takes, when the client first held it, by the
/// match's clock, how long it stands, and how many letters of it the client showed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TypedCaption {
    lines: Box<[TypedLine]>,
    letter: Duration,
    begun: Duration,
    lasts: Duration,
    typed: usize,
}

/// A line of a caption: its text and the count of its letters, when the block reaches it, and when
/// its first letter comes, each from the caption's beginning.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TypedLine {
    text: String,
    letters: usize,
    reached: Duration,
    from: Duration,
}

/// How far a line's shadow falls from it, in logical pixels, as Zero Hour's `DisplayString` draws
/// its drop shadow one pixel right and down.
const SHADOW: Vec2 = Vec2::ONE;

/// The block's width, of its height.
const BLOCK_WIDTH: f32 = 0.8;

impl Plugin for CaptionsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<CaptionTyped>();
        app.add_systems(Startup, Self::lay);
        app.add_systems(
            Update,
            (Self::take.run_if(resource_exists::<MatchRate>), Self::show)
                .chain()
                .run_if(resource_exists::<ShownCaption>)
                .after(ViewSystems),
        );
    }
}

impl CaptionsPlugin {
    /// Spawns the column of the caption's lines at its place, each hidden, of a HUD that gives its
    /// look.
    fn lay(hud: Res<'_, MatchHud>, mut commands: Commands<'_, '_>) {
        let Some(look) = hud.0.captions else {
            return;
        };
        let [left, top] = look.at.map(|share| Val::Percent(share.float() * 100.0));
        let column = Node {
            position_type: PositionType::Absolute,
            left,
            top,
            flex_direction: FlexDirection::Column,
            ..Node::default()
        };
        let column = commands.spawn((column, Pickable::IGNORE)).id();
        let size = f32::from(look.points.get()) * 96.0 / 72.0;
        let lines = (0..look.lines.get())
            .map(|_| {
                let row = (Node::default(), Pickable::IGNORE, ChildOf(column));
                let row = commands.spawn(row).id();
                let text = (
                    Text::default(),
                    TextFont::from_font_size(size),
                    TextLayout::linebreak(LineBreak::NoWrap),
                    TextColor::default(),
                    TextShadow {
                        offset: SHADOW,
                        color: Color::BLACK,
                    },
                    Visibility::Hidden,
                    Pickable::IGNORE,
                    ChildOf(row),
                );
                let text = commands.spawn(text).id();
                let block = (
                    Node {
                        width: Val::Px(size * BLOCK_WIDTH),
                        height: Val::Px(size),
                        ..Node::default()
                    },
                    BackgroundColor::default(),
                    Visibility::Hidden,
                    Pickable::IGNORE,
                    ChildOf(row),
                );
                let block = commands.spawn(block).id();
                CaptionRow { text, block }
            })
            .collect();
        commands.insert_resource(ShownCaption {
            look,
            lines,
            caption: None,
        });
    }

    /// Takes the match's caption as it changes, in place of the one shown, its text from the mode's
    /// package; as the client comes to hold the match, at its join or after a load, none that is
    /// over.
    fn take(
        (time, rate, packages): (
            Res<'_, Time<ViewClock>>,
            Res<'_, MatchRate>,
            Res<'_, ClientPackages>,
        ),
        (tick, captions): (Res<'_, SimTick>, MatchCaptions<'_, '_>),
        mut shown: ResMut<'_, ShownCaption>,
    ) {
        let Ok((cues, caption)) = captions.single() else {
            return;
        };
        let joined = cues.is_added();
        if joined {
            shown.caption = None;
        }
        let Some(caption) = caption.filter(DetectChanges::is_changed) else {
            return;
        };
        let age = tick.start().since(caption.since);
        if joined && age.is_some_and(|age| age >= caption.lasts) {
            return;
        }
        let ClientPackages { packages, texts } = &*packages;
        let id = (packages.data().captions.iter())
            .nth(caption.caption.index())
            .expect("a match's caption is one of its mode's");
        let text = texts
            .text(ShownText::own(&packages.mode().package.header, id))
            .expect("the load checked each caption's text");
        let lasts = rate.lasts(caption.lasts);
        shown.caption = Some(TypedCaption::new(&text, shown.look, time.elapsed(), lasts));
    }

    /// Types the caption shown by the match's clock: each line's letters that came, a message for a
    /// frame's new ones, the block at the line it reached, and, past its end, its fade, until it
    /// goes.
    fn show(
        time: Res<'_, Time<ViewClock>>,
        mut shown: ResMut<'_, ShownCaption>,
        mut typed: MessageWriter<'_, CaptionTyped>,
        mut texts: Query<'_, '_, &mut Text>,
        mut looks: Query<'_, '_, (&mut TextColor, &mut TextShadow, &mut Visibility), With<Text>>,
        mut blocks: Query<'_, '_, (&mut BackgroundColor, &mut Visibility), Without<Text>>,
    ) {
        let shown = &mut *shown;
        let Some(caption) = &mut shown.caption else {
            return;
        };
        let look = shown.look;
        let age = time.elapsed().saturating_sub(caption.begun);
        let alpha = caption.alpha(age, look);
        let standing = age.min(caption.lasts);
        let at = caption.line_at(standing);
        let letters = caption.typed_at(standing);
        if letters > caption.typed {
            typed.write(CaptionTyped);
            caption.typed = letters;
        }
        let [r, g, b, a] = look.color;
        let color = Color::srgba_u8(r, g, b, a);
        let whole = color.alpha();
        let alpha = alpha.map(|alpha| alpha * whole);
        for (place, row) in shown.lines.iter().enumerate() {
            let line = caption.lines.get(place).filter(|_| place <= at);
            if let Some(line) = line {
                set_text(
                    &mut texts,
                    row.text,
                    line.typed_text(standing, caption.letter),
                );
            }
            let show = |visible| {
                if visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                }
            };
            let visible = line.is_some() && alpha.is_some();
            let alpha = alpha.unwrap_or(0.0);
            if let Ok((mut text_color, mut shadow, mut visibility)) = looks.get_mut(row.text) {
                text_color.set_if_neq(TextColor(color.with_alpha(alpha)));
                let dark = Color::BLACK.with_alpha(alpha);
                if shadow.color != dark {
                    shadow.color = dark;
                }
                visibility.set_if_neq(show(visible));
            }
            if let Ok((mut back, mut visibility)) = blocks.get_mut(row.block) {
                back.set_if_neq(BackgroundColor(color.with_alpha(alpha)));
                let blinks = place == at && caption.shows_block(standing, look);
                visibility.set_if_neq(show(visible && blinks));
            }
        }
        if alpha.is_none() {
            shown.caption = None;
        }
    }
}

impl TypedCaption {
    /// The caption `text`, first held at `begun` and standing for `lasts`, typed as `look` types
    /// it: its first lines, each letter one letter's time after the one before it, a line's first
    /// the look's delay after the block reaches it, which is a letter's time after the last letter
    /// of the line before it, as a letter a line's end takes.
    fn new(text: &str, look: CaptionLook, begun: Duration, lasts: Duration) -> Self {
        let letter = Duration::from_secs(60) / NonZeroU32::from(look.letters_per_min).get();
        let delay = Duration::from_millis(u64::from(look.delay_ms));
        let mut reached = Duration::ZERO;
        let lines = text
            .lines()
            .take(NonZeroUsize::from(look.lines).get())
            .map(|line| {
                let letters = line.chars().count();
                let from = reached + delay;
                let typed = TypedLine {
                    text: line.to_owned(),
                    letters,
                    reached,
                    from,
                };
                let count = u32::try_from(letters).expect("a package's text is shorter than a u32");
                reached = from + letter * count;
                typed
            });
        Self {
            lines: lines.collect(),
            letter,
            begun,
            lasts,
            typed: 0,
        }
    }

    /// The place of the line the block stands at, `age` after it began.
    fn line_at(&self, age: Duration) -> usize {
        let reached = self.lines.partition_point(|line| line.reached <= age);
        reached.saturating_sub(1)
    }

    /// The count of its letters that came, `age` after it began.
    fn typed_at(&self, age: Duration) -> usize {
        let lines = self.lines.iter();
        lines.map(|line| line.typed_at(age, self.letter)).sum()
    }

    /// Whether the block shows, `age` after it began: for the look's blink from when it reached
    /// its line, hidden for as long after it, and again.
    fn shows_block(&self, age: Duration, look: CaptionLook) -> bool {
        let reached = self.lines.get(self.line_at(age));
        let since = reached.map_or(age, |line| age - line.reached);
        let blinks = since.as_millis() / NonZeroU128::from(look.blink_ms);
        blinks.is_multiple_of(2)
    }

    /// Its opacity, `age` after it began: whole while it stands, then falling over the look's fade
    /// by the square of how much of it passed, as `InGameUI` takes more of it off each frame; none
    /// once it faded out.
    fn alpha(&self, age: Duration, look: CaptionLook) -> Option<f32> {
        let Some(fading) = age.checked_sub(self.lasts) else {
            return Some(1.0);
        };
        let fade = Duration::from_millis(u64::from(look.fade_ms));
        (fading < fade).then(|| 1.0 - fading.div_duration_f32(fade).powi(2))
    }
}

impl TypedLine {
    /// The count of its letters that came, `age` after its caption began, each `letter` after the
    /// one before it.
    fn typed_at(&self, age: Duration, letter: Duration) -> usize {
        let Some(since) = age.checked_sub(self.from) else {
            return 0;
        };
        let came = since.as_nanos() / letter.as_nanos() + 1;
        usize::try_from(came).map_or(self.letters, |came| came.min(self.letters))
    }

    /// Its letters that came, `age` after its caption began.
    fn typed_text(&self, age: Duration, letter: Duration) -> &str {
        let typed = self.typed_at(age, letter);
        let end = self.text.char_indices().nth(typed);
        &self.text[..end.map_or(self.text.len(), |(at, _)| at)]
    }
}

#[cfg(test)]
mod tests;
