//! The 2027 event pass, Crystal+ with codes, and friends.

use egui::{Color32, Sense, vec2};
use serde_json::json;

use crate::app::state::{AppState, Screen};
use crate::service::{Me, Tier};

use super::super::Ui;
use super::super::theme::*;
use super::super::widgets::{button, card, heading, meter, panel, primary_button, title};

/// The profile from the Crystal server, or a card that says how to get it.
fn connected(ui: &mut egui::Ui, app: &mut AppState) -> Option<Me> {
    if let Some(me) = &app.cookie {
        if let Some(error) = &app.cookie_error {
            ui.colored_label(DANGER, error);
        }
        return Some(me.clone());
    }
    panel(ui, |ui| {
        if app.cookie_busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Connecting to the Crystal server...");
            });
        } else if app.session.is_none() {
            ui.label("Sign in with Microsoft to use this.");
            if button(ui, "Go to Accounts").clicked() {
                app.go_to(Screen::Accounts, ui.ctx());
            }
        } else {
            if let Some(error) = &app.cookie_error {
                ui.colored_label(DANGER, error);
            }
            ui.colored_label(
                MUTED,
                format!(
                    "Server: {}  (change it in Settings)",
                    app.settings.service_url
                ),
            );
            if button(ui, "Try again").clicked() {
                app.connect_cookie();
            }
        }
    });
    None
}

fn date(seconds: i64) -> String {
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = seconds.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{day:02}-{month:02}-{year}")
}

pub fn pass(ui: &mut egui::Ui, app: &mut AppState, assets: &Ui) {
    title(
        ui,
        &assets.logo,
        "2027 Event Pass",
        "1 minute of playing is 1 XP. 30 tiers, all year.",
    );
    let Some(me) = connected(ui, app) else { return };
    let per = me.pass.xp_per_tier.max(1);
    panel(ui, |ui| {
        if me.pass.open {
            heading(
                ui,
                &format!("Tier {} of {}", me.pass.tier, me.pass.tiers.len()),
            );
            meter(
                ui,
                (me.pass.xp % per) as f32 / per as f32,
                ui.available_width(),
                GOLD,
            );
            ui.colored_label(
                MUTED,
                format!("{} / {per} XP to the next tier", me.pass.xp % per),
            );
        } else {
            heading(ui, "Starts January 1, 2027");
            ui.colored_label(MUTED, "You already earn crystals by playing now.");
        }
    });
    let mut claim = None;
    egui::ScrollArea::horizontal()
        .id_salt("tiers")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for tier in &me.pass.tiers {
                    column(ui, assets, &me, tier, per, &mut claim);
                }
            });
            ui.add_space(12.0);
        });
    if let Some((tier, track)) = claim {
        app.cookie_call(
            "/v1/claim",
            Some(json!({"tier": tier, "track": track})),
            "Reward claimed.",
        );
    }
}

fn column(
    ui: &mut egui::Ui,
    assets: &Ui,
    me: &Me,
    tier: &Tier,
    per: u32,
    claim: &mut Option<(u32, &'static str)>,
) {
    ui.vertical(|ui| {
        ui.set_width(128.0);
        let reached = me.pass.xp >= tier.tier * per;
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new(tier.tier.to_string())
                    .font(heavy(18.0))
                    .color(if reached { GOLD } else { MUTED }),
            );
        });
        for (track, reward, taken) in [
            ("free", &tier.free, tier.free_claimed),
            ("plus", &tier.plus, tier.plus_claimed),
        ] {
            let gold = track == "plus";
            card()
                .inner_margin(8.0)
                .stroke(egui::Stroke::new(
                    1.0,
                    if gold {
                        GOLD.gamma_multiply(0.6)
                    } else {
                        BORDER
                    },
                ))
                .show(ui, |ui| {
                    ui.set_width(110.0);
                    ui.set_height(128.0);
                    ui.vertical_centered(|ui| {
                        ui.colored_label(
                            if gold { GOLD } else { MUTED },
                            if gold { "Crystal+" } else { "Free" },
                        );
                        let Some(label) = reward.label() else {
                            ui.add_space(30.0);
                            ui.colored_label(BORDER, "-");
                            return;
                        };
                        if let Some(name) = &reward.accent {
                            let color = ACCENTS
                                .iter()
                                .find(|a| a.0 == name)
                                .map_or(Color32::WHITE, |a| a.1);
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                            ui.painter().rect_filled(rect, 8, color);
                        } else {
                            let icon = if reward.plus_days.is_some() {
                                &assets.plus
                            } else {
                                &assets.logo
                            };
                            ui.add(egui::Image::new((icon.id(), vec2(40.0, 40.0))));
                        }
                        ui.small(label);
                        if taken {
                            ui.colored_label(SUCCESS, "Claimed");
                        } else if reached && (!gold || me.plus) {
                            if button(ui, "Claim").clicked() {
                                *claim = Some((tier.tier, track));
                            }
                        } else {
                            ui.colored_label(MUTED, "Locked");
                        }
                    });
                });
        }
    });
}

pub fn plus(ui: &mut egui::Ui, app: &mut AppState, assets: &Ui) {
    title(
        ui,
        &assets.logo,
        "Crystal+",
        "Paid with crystals you earn by playing. No real money.",
    );
    let Some(me) = connected(ui, app) else { return };
    panel(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new((assets.plus.id(), vec2(110.0, 110.0))));
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("Crystal+").font(heavy(24.0)).color(GOLD));
                for line in [
                    "Five extra mods: Custom Crosshair, FPS Graph, Speedometer, Compass Bar, Waypoint",
                    "Gold Crystal+ logo next to your name",
                    "The Crystal+ row of the event pass",
                ] {
                    ui.label(line);
                }
                if me.plus {
                    ui.colored_label(SUCCESS, format!("Active until {}", date(me.plus_until)));
                }
                let enough = me.cookies >= me.plus_price;
                let text = if me.plus { "ADD 30 DAYS" } else { "GET CRYSTAL+" };
                let price = format!("{} crystals for 30 days", me.plus_price);
                if primary_button(ui, text, &price, vec2(260.0, 52.0), enough).clicked() {
                    app.cookie_call("/v1/plus", Some(json!({})), "Crystal+ activated.");
                }
                if !enough {
                    ui.colored_label(
                        MUTED,
                        format!("{} more crystals needed", me.plus_price - me.cookies),
                    );
                }
            });
        });
    });
    panel(ui, |ui| {
        heading(ui, &format!("You have {} crystals", me.cookies));
        ui.colored_label(
            MUTED,
            format!(
                "1 crystal per 30 minutes in game, at most {} a day. Next one in {} min.",
                me.daily_cap, me.next_cookie_minutes
            ),
        );
        meter(
            ui,
            me.today as f32 / me.daily_cap.max(1) as f32,
            320.0,
            accent(ui.ctx()),
        );
        ui.colored_label(
            MUTED,
            format!(
                "Today: {} of {}  |  Total played: {} h",
                me.today,
                me.daily_cap,
                me.minutes / 60
            ),
        );
    });
    panel(ui, |ui| {
        heading(ui, "Redeem a code");
        ui.horizontal(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(&mut app.code_input)
                    .hint_text("Code")
                    .char_limit(32)
                    .desired_width(260.0)
                    .margin(8.0),
            );
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (button(ui, "Redeem").clicked() || enter) && !app.code_input.trim().is_empty() {
                let code = std::mem::take(&mut app.code_input);
                app.cookie_call(
                    "/v1/redeem",
                    Some(json!({ "code": code.trim() })),
                    "Code redeemed.",
                );
            }
        });
    });
}

pub fn friends(ui: &mut egui::Ui, app: &mut AppState, assets: &Ui) {
    title(
        ui,
        &assets.logo,
        "Friends",
        "See who is online and join their server.",
    );
    if connected(ui, app).is_none() {
        return;
    }
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.friend_input)
                .hint_text("Minecraft name")
                .char_limit(16)
                .desired_width(260.0)
                .margin(8.0),
        );
        if button(ui, "Add friend").clicked() && !app.friend_input.trim().is_empty() {
            let name = std::mem::take(&mut app.friend_input);
            app.cookie_call(
                "/v1/friends",
                Some(json!({ "name": name.trim() })),
                "Request sent.",
            );
        }
        if button(ui, "Refresh").clicked() {
            app.cookie_call("/v1/friends", None, "");
        }
    });
    if app.friends.is_empty() {
        ui.colored_label(
            MUTED,
            "No friends yet. They need to have used Crystal Client once.",
        );
    }
    for friend in app.friends.clone() {
        panel(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                let color = if friend.online { SUCCESS } else { BORDER };
                ui.painter().circle_filled(dot.center(), 5.0, color);
                let icon = if friend.plus {
                    &assets.plus
                } else {
                    &assets.logo
                };
                ui.add(egui::Image::new((icon.id(), vec2(24.0, 24.0))));
                heading(ui, &friend.name);
                ui.colored_label(
                    MUTED,
                    match friend.state.as_str() {
                        "request" => "wants to be your friend",
                        "sent" => "request sent",
                        _ if !friend.online => "offline",
                        _ if friend.server.is_empty() => "online",
                        _ => friend.server.as_str(),
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(ui, "Remove").clicked() {
                        app.cookie_call(
                            "/v1/friends/remove",
                            Some(json!({ "uuid": friend.uuid })),
                            "Removed.",
                        );
                    }
                    if friend.state == "request" && button(ui, "Accept").clicked() {
                        app.cookie_call(
                            "/v1/friends",
                            Some(json!({ "name": friend.name })),
                            "Friend added.",
                        );
                    }
                    let joinable = friend.online && !friend.server.is_empty();
                    if joinable && button(ui, "Join").clicked() {
                        app.play(Some(friend.server.clone()));
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dates() {
        assert_eq!(super::date(0), "01-01-1970");
        assert_eq!(super::date(1_798_761_600), "01-01-2027");
    }
}
