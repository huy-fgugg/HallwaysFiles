//! Admin panel (F8 in a run, or Pause → Admin Panel). Locked behind a code.
//! Once unlocked for the session it can spawn items for you, and kill,
//! revive, jumpscare or give you Lumens. The code ships inside the game, so
//! it's a party tool, not real security.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use serde::{Deserialize, Serialize};

use crate::audio::{PlaySfx, Sfx};
use crate::items::{Inventory, ItemKind};
use crate::run::{CameraShake, RunState, Subtitle};
use crate::state::{AppState, Overlay, Screen};
use crate::theme::UiTheme;
use crate::ui::focus::{spawn_button, InitialFocus, MenuAction, MenuActivated};
use crate::ui::play_menu::{field_row, FieldKind, TextField};

pub const ADMIN_CODE: &str = "58470";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdminAction {
    Kill,
    Revive,
    Jumpscare,
    /// +50 Lumens.
    GiveLumens,
}

/// Unlocked for the rest of the session once the right code is entered.
#[derive(Resource, Debug, Default)]
pub struct AdminUnlocked(pub bool);

/// Something an admin did to this player.
#[derive(Message, Debug, Clone)]
pub struct AdminEffect {
    pub action: AdminAction,
}

/// Seconds left on the jumpscare overlay.
#[derive(Resource, Debug, Default)]
struct Jumpscare(f32);

#[derive(Component)]
struct ScareOverlay;
#[derive(Component)]
struct ScareFace;
#[derive(Component)]
struct AdminMessage;

const SCARE_TIME: f32 = 1.3;

pub struct AdminPlugin;

impl Plugin for AdminPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AdminUnlocked>()
            .init_resource::<Jumpscare>()
            .add_message::<AdminEffect>()
            .add_systems(OnEnter(Screen::Admin), spawn_panel)
            .add_systems(OnEnter(AppState::Playing), spawn_scare_overlay)
            .add_systems(
                Update,
                (
                    open_panel.run_if(in_state(Screen::Hud)),
                    (submit_code, panel_actions, close_on_escape).chain().run_if(in_state(Screen::Admin)),
                    apply_effects,
                    animate_scare,
                )
                    .chain()
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

fn open_panel(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<Overlay>>) {
    if keys.just_pressed(KeyCode::F8) {
        next.set(Overlay::Admin);
    }
}

fn close_on_escape(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<Overlay>>) {
    if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::F8) {
        next.set(Overlay::None);
    }
}

/// Root of the admin panel (rebuilt in place when it unlocks).
#[derive(Component)]
struct AdminRoot;

fn spawn_panel(mut commands: Commands, theme: Res<UiTheme>, unlocked: Res<AdminUnlocked>) {
    build_panel(&mut commands, &theme, unlocked.0);
}

/// A compact panel button.
fn small_btn(row: &mut ChildSpawnerCommands, t: &UiTheme, label: &str, action: MenuAction, order: i32, w: f32) {
    let b = spawn_button(row, t, label, action, order, false);
    row.commands().entity(b).entry::<Node>().and_modify(move |mut n| {
        n.width = px(w);
        n.min_width = px(w);
        n.height = px(40);
        n.padding = UiRect::horizontal(px(6));
    });
}

fn build_panel(commands: &mut Commands, theme: &UiTheme, unlocked: bool) {
    let t = theme.clone();
    commands
        .spawn((t.screen_root(false), GlobalZIndex(30), DespawnOnExit(Screen::Admin), AdminRoot, Name::new("Admin panel")))
        .with_children(|root| {
            // Heading and Close side by side above the (scrolling) panel, so
            // Close is always on screen however long the panel gets.
            root.spawn(Node { column_gap: px(24), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|top| {
                top.spawn(t.heading_text("ADMIN PANEL"));
                if unlocked {
                    let close = spawn_button(top, &t, "Close", MenuAction::CloseAdmin, 100, false);
                    top.commands().entity(close).entry::<Node>().and_modify(|mut n| {
                        n.min_width = px(160);
                        n.width = px(160);
                        n.min_height = px(46);
                    });
                }
            });
            // Never squash the panel (it scrolls if it really is too tall).
            root.spawn(t.panel(560.0)).entry::<Node>().and_modify(|mut n| n.flex_shrink = 0.0).entity().with_children(|p| {
                if !unlocked {
                    p.spawn(t.dim_text("Enter the admin code, then press Enter or Unlock."));
                    // The code box is selected straight away: just type.
                    let field = field_row(p, &t, FieldKind::AdminCode, "", 0);
                    p.commands().entity(field).insert(InitialFocus);
                    spawn_button(p, &t, "Unlock", MenuAction::AdminUnlock, 1, false);
                    p.spawn((Text::new(""), t.font(false, t.size_small), TextColor(t.danger), AdminMessage));
                    spawn_button(p, &t, "Close", MenuAction::CloseAdmin, 2, false);
                    return;
                }
                p.spawn((Text::new("SPAWN ITEM (FOR YOU)"), t.font(true, t.size_small), TextColor(t.interact)));
                // Fixed rows of three (a wrapping row is measured as one line,
                // which squashed the panel and hid the buttons below it).
                let items: Vec<ItemKind> = ItemKind::ALL.into_iter().collect();
                for (r, chunk) in items.chunks(3).enumerate() {
                    p.spawn(Node { column_gap: px(8), ..default() }).with_children(|row| {
                        for (j, k) in chunk.iter().copied().enumerate() {
                            let i = r * 3 + j;
                            let id = spawn_button(row, &t, item_label(k), MenuAction::AdminSpawn(k), i as i32, i == 0);
                            row.commands().entity(id).entry::<Node>().and_modify(|mut n| {
                                n.width = px(170);
                                n.min_width = px(170);
                            });
                        }
                    });
                }
                p.spawn((Text::new("YOU"), t.font(true, t.size_small), TextColor(t.interact), Node { margin: UiRect::top(px(10)), ..default() }));
                p.spawn(Node { column_gap: px(6), ..default() }).with_children(|row| {
                    for (j, (label, action)) in [("Kill", AdminAction::Kill), ("Revive", AdminAction::Revive), ("Scare", AdminAction::Jumpscare), ("+50 Lumens", AdminAction::GiveLumens)].into_iter().enumerate() {
                        small_btn(row, &t, label, MenuAction::Admin(0, action), 20 + j as i32, if j == 3 { 150.0 } else { 110.0 });
                    }
                });
                p.spawn((Text::new(""), t.font(false, t.size_small), TextColor(t.text_dim), AdminMessage));
            });
        });
}

fn item_label(k: ItemKind) -> &'static str {
    match k {
        ItemKind::Flashlight => "Flashlight",
        ItemKind::Lockpick => "Lockpick",
        ItemKind::Vitamins => "Vitamins",
        ItemKind::Bandage => "Bandage",
        ItemKind::SkeletonKey => "Skeleton Key",
        ItemKind::Battery => "Battery",
        ItemKind::MedKit => "Med Kit",
        ItemKind::LuckyCharm => "Lucky Charm",
    }
}

#[allow(clippy::too_many_arguments)]
/// Enter in the code box unlocks (no need to move to the button).
fn submit_code(keys: Res<ButtonInput<KeyCode>>, focus: Res<bevy::input_focus::InputFocus>, fields: Query<&TextField>, mut out: MessageWriter<MenuActivated>) {
    if !keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        return;
    }
    if focus.get().and_then(|e| fields.get(e).ok()).is_some_and(|f| f.kind == FieldKind::AdminCode) {
        out.write(MenuActivated(MenuAction::AdminUnlock));
    }
}

#[allow(clippy::too_many_arguments)]
fn panel_actions(
    mut commands: Commands,
    theme: Res<UiTheme>,
    roots: Query<Entity, With<AdminRoot>>,
    mut reader: MessageReader<MenuActivated>,
    mut unlocked: ResMut<AdminUnlocked>,
    mut next: ResMut<NextState<Overlay>>,
    fields: Query<&TextField>,
    mut msg: Query<&mut Text, With<AdminMessage>>,
    mut inv: ResMut<Inventory>,
    cfg: Res<crate::data::ItemConfig>,
    mut effects: MessageWriter<AdminEffect>,
) {
    let mut say = |s: String| {
        for mut t in &mut msg {
            t.0 = s.clone();
        }
    };
    for MenuActivated(a) in reader.read() {
        match *a {
            MenuAction::CloseAdmin => next.set(Overlay::None),
            MenuAction::AdminUnlock => {
                let code = fields.iter().find(|f| f.kind == FieldKind::AdminCode).map(|f| f.value.clone()).unwrap_or_default();
                if code == ADMIN_CODE {
                    unlocked.0 = true;
                    // Rebuild the panel in place with the unlocked controls.
                    for e in &roots {
                        commands.entity(e).try_despawn();
                    }
                    build_panel(&mut commands, &theme, true);
                } else {
                    say("Wrong code.".into());
                }
            }
            MenuAction::AdminSpawn(k) if unlocked.0 => {
                let _ = inv.add(k, &cfg);
                say(format!("Spawned: {}.", item_label(k)));
            }
            MenuAction::Admin(_, action) if unlocked.0 => {
                effects.write(AdminEffect { action });
                say(match action {
                    AdminAction::Kill => "Killed yourself.".into(),
                    AdminAction::Revive => "Revived yourself.".into(),
                    AdminAction::Jumpscare => "Jumpscared yourself.".into(),
                    AdminAction::GiveLumens => "Gave yourself 50 Lumens.".into(),
                });
                // Close the panel so you can see it happen.
                next.set(Overlay::None);
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_effects(
    mut effects: MessageReader<AdminEffect>,
    mut run: ResMut<RunState>,
    overlay: Res<State<Overlay>>,
    mut next: ResMut<NextState<Overlay>>,
    mut death: ResMut<crate::hollow::DeathCause>,
    mut chase: ResMut<crate::hollow::ChaseState>,
    mut scare: ResMut<Jumpscare>,
    mut sfx: MessageWriter<PlaySfx>,
    mut shake: ResMut<CameraShake>,
    mut subs: MessageWriter<Subtitle>,
    settings: Res<crate::settings::Settings>,
) {
    for e in effects.read() {
        match e.action {
            AdminAction::Kill => {
                if *overlay.get() != Overlay::Dead {
                    run.vitality = 0.0;
                    *death = crate::hollow::DeathCause {
                        title: "AN ADMIN ENDED YOUR RUN".into(),
                        cause: "You used the admin panel on yourself.".into(),
                        lesson: "Not your fault. Retry, or revive yourself from the admin panel.".into(),
                    };
                    next.set(Overlay::Dead);
                }
            }
            AdminAction::Revive => {
                *chase = crate::hollow::ChaseState::default();
                run.vitality = 100.0;
                if *overlay.get() == Overlay::Dead {
                    next.set(Overlay::None);
                }
                subs.write(Subtitle::info("You were revived."));
            }
            AdminAction::Jumpscare => {
                scare.0 = SCARE_TIME;
                sfx.write(PlaySfx(Sfx::Stinger));
                if !settings.limit_loud_sounds {
                    sfx.write(PlaySfx(Sfx::SurgeRoar));
                }
                shake.add(1.0);
            }
            AdminAction::GiveLumens => {
                run.lumens += 50;
                sfx.write(PlaySfx(Sfx::Pickup));
                subs.write(Subtitle::info("+50 Lumens."));
            }
        }
    }
}

/// A full-screen face: an original cracked porcelain mask with hollow eyes.
fn scare_image() -> Image {
    const N: usize = 256;
    let mut px = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let u = (x as f32 / N as f32) * 2.0 - 1.0;
            let v = (y as f32 / N as f32) * 2.0 - 1.0;
            let face = (u / 0.72).powi(2) + ((v + 0.05) / 0.92).powi(2) < 1.0;
            let eye = |cx: f32| ((u - cx) / 0.2).powi(2) + ((v + 0.18) / 0.27).powi(2) < 1.0;
            let pupil = |cx: f32| ((u - cx) / 0.035).powi(2) + ((v + 0.14) / 0.035).powi(2) < 1.0;
            let mouth = (u / 0.42).powi(2) + ((v - 0.45) / 0.2).powi(2) < 1.0;
            let tooth = mouth && v < 0.42 && ((u * 14.0).fract().abs() < 0.45) && v > 0.3 - (u * 14.0).fract().abs() * 0.1;
            let crack = ((u * 9.0 + v * 3.0).sin() * 0.5 - (v * 7.0 - u * 2.0).cos() * 0.4).abs() < 0.03 && v < 0.3;
            let mut c = [0u8, 0, 0, 0];
            if face {
                let shade = (1.0 - (u * u + v * v) * 0.35).clamp(0.4, 1.0);
                c = [(232.0 * shade) as u8, (226.0 * shade) as u8, (214.0 * shade) as u8, 255];
                if crack {
                    c = [60, 52, 48, 255];
                }
                if eye(-0.3) || eye(0.3) {
                    c = [6, 4, 4, 255];
                }
                if pupil(-0.3) || pupil(0.3) {
                    c = [250, 245, 235, 255];
                }
                if mouth {
                    c = if tooth { [210, 200, 180, 255] } else { [10, 4, 4, 255] };
                }
            }
            let i = (y * N + x) * 4;
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    Image::new(Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 }, TextureDimension::D2, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

fn spawn_scare_overlay(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let face = images.add(scare_image());
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            BackgroundColor(Color::NONE),
            GlobalZIndex(90),
            Visibility::Hidden,
            Pickable::IGNORE,
            crate::theme::PassThrough,
            ScareOverlay,
            DespawnOnExit(AppState::Playing),
        ))
        .with_child((ImageNode::new(face), Node { height: percent(100), aspect_ratio: Some(1.0), ..default() }, ScareFace));
}

fn animate_scare(
    time: Res<Time<Real>>,
    mut scare: ResMut<Jumpscare>,
    settings: Res<crate::settings::Settings>,
    mut overlay: Query<(&mut Visibility, &mut BackgroundColor), With<ScareOverlay>>,
    mut face: Query<&mut Node, With<ScareFace>>,
) {
    let active = scare.0 > 0.0;
    scare.0 = (scare.0 - time.delta_secs()).max(0.0);
    let k = 1.0 - scare.0 / SCARE_TIME;
    for (mut v, mut bg) in &mut overlay {
        *v = if active { Visibility::Inherited } else { Visibility::Hidden };
        // Red-black flicker unless Reduce Flashing is on.
        let flick = if settings.reduce_flashing { 0.85 } else if (k * 30.0) as i32 % 2 == 0 { 0.95 } else { 0.7 };
        bg.0 = Color::srgba(0.25 * (1.0 - k), 0.0, 0.0, flick);
    }
    for mut n in &mut face {
        // Lunges toward the camera.
        n.height = percent(70.0 + 60.0 * k.min(0.4) / 0.4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code() {
        assert_eq!(ADMIN_CODE, "58470");
    }

    #[test]
    fn scare_face_has_eyes() {
        let img = scare_image();
        let data = img.data.unwrap();
        let dark = data.chunks(4).filter(|p| p[3] == 255 && p[0] < 20).count();
        assert!(dark > 2000);
    }
}
