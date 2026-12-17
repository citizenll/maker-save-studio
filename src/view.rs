use super::*;
include!("renderer.rs");
pub struct Icons;
include!(concat!(env!("OUT_DIR"), "/icons.rs"));
impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        Ok(icon_bytes(path).map(std::borrow::Cow::Borrowed))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

const INK: u32 = 0x18181b;
const GRAY: u32 = 0x71717a;
const EDGE: u32 = 0xe4e4e7;
const FAINT: u32 = 0xf4f4f5;
const SOFT: u32 = 0xfafafa;
const PAPER: u32 = 0xffffff;
const GREEN: u32 = 0x087859;
const AMBER: u32 = 0xb45309;
type Button = Stateful<Div>;
type Cx<'a> = Context<'a, Studio>;
fn row() -> Div {
    div().flex().flex_row().items_center().min_w_0()
}
fn col() -> Div {
    div().flex().flex_col().min_w_0()
}
fn txt(s: impl ToString) -> Div {
    div().child(s.to_string()).truncate()
}
fn sub(s: impl ToString) -> Div {
    txt(s).text_size(px(12.)).text_color(rgb(GRAY))
}
fn strong(s: impl ToString) -> Div {
    txt(s).font_weight(FontWeight::SEMIBOLD)
}
fn space() -> Div {
    div().flex_1()
}
fn line() -> Div {
    div().flex_shrink_0().h(px(1.)).bg(rgb(EDGE)).w_full()
}
fn panel() -> Div {
    col()
        .bg(rgb(PAPER))
        .border_1()
        .border_color(rgb(EDGE))
        .rounded(px(12.))
        .flex_shrink_0()
        .p(px(20.))
        .gap(px(15.))
}
fn ic(icon: &'static str, n: f32, c: u32) -> impl IntoElement {
    svg()
        .path(icon)
        .size(px(n))
        .flex_shrink_0()
        .text_color(rgb(c))
}
fn tag(t: &str, c: u32, b: u32) -> Div {
    row()
        .flex_shrink_0()
        .bg(rgb(b))
        .rounded(px(5.))
        .px(px(8.))
        .h(px(23.))
        .text_size(px(12.))
        .text_color(rgb(c))
        .child(t.to_owned())
}
fn click(id: impl ToString, a: Act, cx: &Cx) -> Button {
    baseclick(id, a, cx)
        .hover(|d| d.bg(rgb(FAINT)))
        .active(|d| d.bg(rgb(EDGE)))
}
fn baseclick(id: impl ToString, a: Act, cx: &Cx) -> Button {
    row()
        .id(SharedString::from(id.to_string()))
        .cursor_pointer()
        .rounded(px(7.))
        .gap(px(7.))
        .flex_shrink_0()
        .on_click(cx.listener(move |s, _: &ClickEvent, w, cx| s.act(a.clone(), w, cx)))
}
fn btn(label: &str, icon: &'static str, a: Act, primary: bool, cx: &Cx) -> Button {
    let c = if primary { PAPER } else { INK };
    baseclick(format!("b-{label}-{icon}"), a, cx)
        .h(px(35.))
        .px(px(12.))
        .justify_center()
        .border_1()
        .bg(rgb(if primary { INK } else { PAPER }))
        .border_color(rgb(if primary { INK } else { EDGE }))
        .text_color(rgb(c))
        .when(!primary, |e| {
            e.hover(|d| d.bg(rgb(FAINT))).active(|d| d.bg(rgb(EDGE)))
        })
        .when(primary, |e| {
            e.hover(|d| d.bg(rgb(0x343438)))
                .active(|d| d.bg(rgb(0x494950)))
        })
        .when(!icon.is_empty(), |e| e.child(ic(icon, 15., c)))
        .when(!label.is_empty(), |e| e.child(label.to_string()))
}
fn ghost(id: &str, icon: &'static str, a: Act, cx: &Cx) -> Button {
    click(id, a, cx)
        .size(px(30.))
        .justify_center()
        .child(ic(icon, 16., GRAY))
}
fn input(f: &Field, icon: &'static str, win: &Window, cx: &Cx) -> Button {
    let h = f.focus_handle(cx);
    let active = h.is_focused(win);
    row()
        .id(("field", f.entity_id()))
        .h(px(36.))
        .w_full()
        .px(px(10.))
        .gap(px(8.))
        .cursor_text()
        .border_1()
        .rounded(px(7.))
        .border_color(rgb(if active { 0x52525b } else { 0xdadadd }))
        .bg(rgb(PAPER))
        .when(active, |e| e.shadow_sm())
        .on_mouse_down(MouseButton::Left, move |_, w, cx| h.focus(w, cx))
        .when(!icon.is_empty(), |e| e.child(ic(icon, 15., GRAY)))
        .child(div().flex_1().min_w_0().child(f.clone()))
}
fn stamp(h: &Record) -> String {
    h.value["savedAt"]
        .as_i64()
        .and_then(|ts| jiff::Timestamp::from_second(ts).ok())
        .map(|t| {
            t.to_zoned(jiff::tz::TimeZone::fixed(jiff::tz::Offset::constant(8)))
                .strftime("%Y-%m-%d  %H:%M:%S")
                .to_string()
        })
        .unwrap_or_else(|| "未知时间".to_owned())
}
fn paragraph(s: impl ToString) -> Div {
    div()
        .text_color(rgb(0x52525b))
        .line_height(px(23.))
        .child(s.to_string())
}
impl Studio {
    fn side(&self, w: &Window, cx: &Cx) -> Div {
        let filter = value(&self.filter, cx).to_lowercase();
        let mut list = col()
            .id("library")
            .gap_1()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        let mut count = 0;
        for (i, g) in self.games.iter().enumerate() {
            if !format!("{}{}{}", g.title, g.folder, g.project_id)
                .to_lowercase()
                .contains(&filter)
            {
                continue;
            }
            count += 1;
            let active = self.offline.is_none() && i == self.game;
            let item = click(format!("game-{i}"), Act::Game(i), cx)
                .h(px(38.))
                .px(px(11.))
                .gap(px(11.))
                .w_full()
                .when(active, |e| {
                    e.bg(rgb(0xececef)).font_weight(FontWeight::SEMIBOLD)
                })
                .child(ic(g.icon(), 17., if g.bbq() { 0xe65e22 } else { 0x52525b }))
                .child(txt(g.title.split('：').next().unwrap_or_default()).flex_1())
                .when(active, |e| e.child(ic("chevron-right", 14., GRAY)));
            list = list.child(item);
        }
        col()
            .w(px(220.))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(SOFT))
            .border_r_1()
            .border_color(rgb(EDGE))
            .px(px(13.))
            .gap(px(12.))
            .child(
                row()
                    .h(px(64.))
                    .gap(px(10.))
                    .px(px(5.))
                    .child(
                        row()
                            .justify_center()
                            .size(px(32.))
                            .bg(rgb(0x087263))
                            .rounded(px(9.))
                            .child(ic("studio", 22., PAPER)),
                    )
                    .child(
                        col()
                            .child(strong("Save Studio").text_size(px(16.)))
                            .child(sub("TapTap Maker").text_size(px(11.))),
                    ),
            )
            .child(btn("添加游戏", "plus", Act::AddGame, false, cx).w_full())
            .child(input(&self.filter, "search", w, cx))
            .child(
                row()
                    .px(px(6.))
                    .mt(px(5.))
                    .child(sub(format!("已上架   {count}")))
                    .child(space())
                    .when(!self.library.projects.is_empty(), |e| {
                        e.child(ghost("refresh", "refresh-cw", Act::Refresh, cx))
                    }),
            )
            .child(list.when(count == 0, |e| {
                e.child(
                    sub(if self.library.projects.is_empty() {
                        "尚未添加游戏"
                    } else {
                        "未找到匹配的游戏"
                    })
                    .p_2(),
                )
            }))
            .when(!self.library_state.is_empty(), |e| {
                e.child(
                    row()
                        .px_2()
                        .gap_2()
                        .child(ic(
                            if self.syncing {
                                "refresh-cw"
                            } else if self.library_state.starts_with("已") {
                                "circle-check"
                            } else {
                                "info"
                            },
                            14.,
                            if self.library_state.starts_with("已") {
                                GREEN
                            } else {
                                GRAY
                            },
                        ))
                        .child(sub(&self.library_state)),
                )
            })
            .child(line())
            .child(
                click("project", Act::Open(Dialog::Project), cx)
                    .h(px(32.))
                    .px_2()
                    .child(ic("folder-cog", 16., GRAY))
                    .child("游戏库管理"),
            )
            .child(
                click("connect", Act::Open(Dialog::Connect), cx)
                    .px_2()
                    .mb(px(12.))
                    .h(px(50.))
                    .gap(px(10.))
                    .child(
                        row()
                            .size(px(31.))
                            .rounded_full()
                            .bg(rgb(if self.session.is_some() {
                                0xdff8ed
                            } else {
                                0xececef
                            }))
                            .justify_center()
                            .child(ic(
                                "cloud",
                                17.,
                                if self.expired {
                                    AMBER
                                } else if self.session.is_some() {
                                    GREEN
                                } else {
                                    GRAY
                                },
                            )),
                    )
                    .child(
                        col()
                            .flex_1()
                            .child(strong("Maker 会话"))
                            .child(sub(if self.expired {
                                "登录失效 · 点击更新"
                            } else if self.session.is_some() {
                                "已保存 · 自动复用"
                            } else {
                                "未连接 · 点击连接"
                            })),
                    )
                    .child(ic("chevrons-up-down", 14., GRAY)),
            )
    }
    fn top(&self, cx: &Cx) -> Div {
        row()
            .w_full()
            .h(px(58.))
            .flex_shrink_0()
            .px(px(20.))
            .border_b_1()
            .border_color(rgb(EDGE))
            .gap(px(12.))
            .child(ghost("side", "panel-left", Act::Fold, cx))
            .child(div().h(px(17.)).w(px(1.)).bg(rgb(EDGE)))
            .child(sub("游戏库"))
            .child(ic("chevron-right", 14., GRAY))
            .child(strong(&self.game().title).min_w_0().flex_1())
            .child(btn("粘贴响应", "clipboard-paste", Act::Paste, false, cx))
            .child(btn("导入文件", "folder-open", Act::PickFile, false, cx))
            .child(self.adapter_buttons(cx))
    }
    fn search(&self, w: &Window, cx: &Cx) -> Div {
        if self.offline.is_some() {
            return row()
                .gap_3()
                .child(strong(&self.game().title).text_size(px(21.)))
                .child(tag("离线适配预览", GREEN, 0xe4f6ef))
                .child(
                    sub(if self.game().bundle {
                        format!("组合读取 · {} 个 Key", self.game().keys.len())
                    } else {
                        format!("主 Key · {}", self.game().keys[0])
                    })
                    .min_w_0()
                    .flex_1(),
                )
                .child(btn("退出预览", "x", Act::LeaveAdapter, false, cx));
        }
        if let Some(msg) = &self.game().invalid {
            return panel()
                .child(strong("适配文件校验失败"))
                .child(paragraph(msg))
                .child(sub("请修正文件后重载适配。"))
                .child(btn("重载适配", "refresh-cw", Act::ReloadAdapter, false, cx));
        }
        col()
            .gap(px(13.))
            .flex_shrink_0()
            .child(
                row()
                    .gap(px(12.))
                    .child(strong("玩家存档").text_size(px(23.)))
                    .child(tag("正式环境", 0x52525b, FAINT))
                    .child(space())
                    .when(w.viewport_size().width < px(1120.), |e| {
                        e.child(btn(
                            if self.session.is_some() {
                                "Maker 会话"
                            } else {
                                "连接 Maker"
                            },
                            "cloud",
                            Act::Open(Dialog::Connect),
                            false,
                            cx,
                        ))
                    })
                    .child(btn("重载适配", "refresh-cw", Act::ReloadAdapter, false, cx))
                    .child(ic("shield-check", 15., GRAY))
                    .child(sub("云端只读")),
            )
            .child(
                row()
                    .gap(px(10.))
                    .child(
                        col()
                            .flex_1()
                            .gap(px(7.))
                            .child(strong("玩家 UID"))
                            .child(input(&self.uid, "user-round", w, cx)),
                    )
                    .child(col().flex_1().gap(px(7.)).child(strong("存档 Key")).child(
                        if self.game().bundle {
                            row()
                                .gap_2()
                                .h(px(36.))
                                .child(ic("layers-3", 16., GRAY))
                                .child(txt(format!("组合读取 · {} 项", self.game().keys.len())))
                        } else {
                            row()
                                .gap(px(6.))
                                .child(div().min_w_0().flex_1().child(input(
                                    &self.key,
                                    "key-round",
                                    w,
                                    cx,
                                )))
                                .child(btn("", "chevron-down", Act::Open(Dialog::Keys), false, cx))
                        },
                    ))
                    .child(div().mt(px(25.)).child(if self.job.is_some() {
                        btn("取消查询", "x", Act::Stop, true, cx)
                    } else {
                        btn("查询存档", "search", Act::Query, true, cx)
                    })),
            )
    }
    fn title(&self, o: &Opened, cx: &Cx) -> Div {
        let mut r = row().gap(px(10.)).flex_shrink_0();
        if o.sample {
            r = r
                .child(tag("本地示例", AMBER, 0xfff4de))
                .child(sub("演示数据，不关联玩家"));
        } else {
            if !o.uid.is_empty() {
                r = r.child(strong(format!("UID  {}", o.uid)))
            }
            r = r.child(tag(&o.origin, INK, FAINT));
            if let Some(h) = &o.head {
                r = r.child(sub(stamp(h)));
                if !h.history() {
                    r = r.child(sub(format!("#{}", h.value["seq"])))
                }
            }
        }
        r = r.child(space());
        if self.heads.len() > 1 {
            r = r.child(btn(
                &format!("切换版本 · {}", self.heads.len()),
                "history",
                Act::Open(Dialog::Versions),
                false,
                cx,
            ))
        }
        if !o.sample {
            r = r.child(btn("导出原件", "download", Act::Save(true), false, cx))
        }
        r
    }
    fn metric(&self, title: &str, v: String, icon: &'static str) -> Div {
        col()
            .flex_1()
            .gap(px(10.))
            .border_1()
            .border_color(rgb(EDGE))
            .rounded(px(10.))
            .px(px(15.))
            .py(px(13.))
            .child(
                row()
                    .child(sub(title))
                    .child(space())
                    .child(ic(icon, 16., GRAY)),
            )
            .child(strong(&v).text_size(px(if v.len() > 15 {
                16.
            } else if v.len() > 11 {
                19.
            } else {
                22.
            })))
    }
    fn tabs(&self, s: &Snapshot, cx: &Cx) -> Div {
        let mut strip = row().gap(px(4.)).rounded(px(8.)).bg(rgb(FAINT)).p(px(4.));
        for i in 1..=3 {
            let empty = s.doc["slots"][i.to_string()].is_null();
            let active = self.slot == i;
            if empty {
                strip = strip.child(
                    sub(format!("{i} 号档 · 空"))
                        .px(px(12.))
                        .text_color(rgb(0xa1a1aa)),
                );
                continue;
            }
            strip = strip.child(
                click(format!("slot{i}"), Act::Slot(i), cx)
                    .px(px(16.))
                    .h(px(28.))
                    .text_color(rgb(if active { INK } else { GRAY }))
                    .when(active, |e| {
                        e.bg(rgb(PAPER))
                            .shadow_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(format!("{i} 号档")),
            );
        }
        row()
            .gap_2()
            .flex_shrink_0()
            .child(strip)
            .child(space())
            .when(self.game().ui.is_some(), |e| {
                e.child(
                    click("insights", Act::Tab(if self.tab == 3 { 0 } else { 3 }), cx)
                        .h(px(33.))
                        .px_3()
                        .when(self.tab == 3, |r| r.bg(rgb(FAINT)))
                        .child(ic("chart-line", 15., GRAY))
                        .child("经营分析"),
                )
            })
            .children(
                [
                    ("经营明细", "chart-no-axes-column", 1),
                    ("原始数据", "code-xml", 2),
                ]
                .into_iter()
                .map(|(name, ico, t)| {
                    click(
                        format!("tab{t}"),
                        Act::Tab(if self.tab == t { 0 } else { t }),
                        cx,
                    )
                    .h(px(33.))
                    .px_3()
                    .when(self.tab == t, |e| e.bg(rgb(FAINT)))
                    .child(ic(ico, 15., GRAY))
                    .child(name)
                }),
            )
    }
    fn editor(&self, s: &Snapshot, w: &Window, cx: &Cx) -> Div {
        let snap = &s.doc["slots"][self.slot.to_string()];
        let c = &snap["career"];
        let (stage, cap) = bbq::STAGES[number(&c["stage"]) as usize];
        let phase = match snap["phase"].as_str() {
            Some("closed") => "已收摊",
            Some("afternoon") => "营业准备",
            _ => "经营中",
        };
        let mut form = panel().flex_1().gap(px(16.)).child(
            row()
                .gap(px(8.))
                .child(ic("sliders-horizontal", 17., INK))
                .child(strong("存档编辑").text_size(px(16.)))
                .child(space())
                .child(sub("仅修改本地副本")),
        );
        let fields = &self.forms[self.slot - 1];
        let field = |i: usize| {
            let (k, name) = EDIT[i];
            let cap = value(&fields[4], cx)
                .parse::<usize>()
                .ok()
                .and_then(|k| bbq::STAGES.get(k))
                .map_or(cap, |x| x.1);
            let changed = value(&fields[i], cx) != bbq::display(k, &c[k]);
            let note = match i {
                1 => "0 – 100".into(),
                2 => format!("当前上限 {cap}"),
                3 => "0 – 6".into(),
                4 => value(&fields[4], cx)
                    .parse::<usize>()
                    .ok()
                    .and_then(|k| bbq::STAGES.get(k))
                    .map_or("0 – 5", |x| x.0)
                    .into(),
                5 => "1 – 100001".into(),
                _ => String::new(),
            };
            col()
                .gap(px(7.))
                .flex_1()
                .child(
                    row()
                        .gap_1()
                        .child(txt(name))
                        .when(changed, |d| {
                            d.child(div().size(px(6.)).bg(rgb(AMBER)).rounded_full())
                        })
                        .child(space())
                        .child(sub(note).text_size(px(11.))),
                )
                .child(input(&fields[i], "", w, cx))
        };
        for (a, b) in [(0, 1), (2, 3), (4, 5)] {
            form = form.child(row().gap(px(18.)).child(field(a)).child(field(b)))
        }
        form = form.child(
            row()
                .gap_2()
                .child(ic("info", 14., GRAY))
                .child(sub("修改经营阶段或晚数不会自动补发奖励、补齐历史。")),
        );
        let hist = s.rows(self.slot);
        let recent = &hist[hist.len().saturating_sub(14)..];
        let max = recent
            .iter()
            .map(|r| number(&r["profit"]).unsigned_abs())
            .max()
            .unwrap_or(1)
            .max(1);
        let sum = recent
            .iter()
            .map(|r| number(&r["profit"]))
            .fold(0i64, i64::saturating_add);
        let mut graph = row().items_end().gap(px(5.)).h(px(66.)).w_full();
        for r in recent {
            let n = number(&r["profit"]);
            let height = if n == 0 {
                2.
            } else {
                (n.unsigned_abs() as f32 / max as f32 * 64.).max(3.)
            };
            graph = graph.child(
                div()
                    .flex_1()
                    .max_w(px(32.))
                    .rounded(px(3.))
                    .h(px(height))
                    .bg(rgb(if n < 0 { 0xf87171 } else { 0x189777 })),
            );
        }
        let mut side = panel()
            .w(relative(0.36))
            .gap(px(10.))
            .child(
                row()
                    .gap(px(9.))
                    .child(ic("store", 17., INK))
                    .child(strong("经营概况").text_size(px(16.)))
                    .child(space())
                    .child(tag(phase, GREEN, 0xe8f7f0)),
            )
            .child(
                row()
                    .child(sub("当前门店"))
                    .child(space())
                    .child(strong(stage)),
            )
            .child(
                row()
                    .child(sub("餐桌数量"))
                    .child(space())
                    .child(txt(format!("{} / {cap} 桌", c["tables"]))),
            )
            .child(line())
            .child(
                row()
                    .child(sub(format!("近 {} 晚累计利润", recent.len())))
                    .child(space())
                    .child(ic("chart-line", 16., GRAY)),
            );
        if recent.is_empty() {
            side = side.child(sub("暂无经营记录"))
        } else {
            side = side
                .child(strong(bbq::yuan(sum)).text_size(px(19.)))
                .child(graph)
                .child(
                    row()
                        .child(sub(format!("第 {} 晚", recent[0]["n"])))
                        .child(space())
                        .child(sub(format!("第 {} 晚", recent.last().unwrap()["n"]))),
                );
        }
        side = side.child(
            click("details", Act::Tab(1), cx)
                .h(px(27.))
                .justify_between()
                .text_color(rgb(GREEN))
                .child("查看经营明细")
                .child(ic("arrow-right", 15., GREEN)),
        );
        col()
            .gap(px(16.))
            .flex_shrink_0()
            .child(
                row()
                    .gap(px(12.))
                    .items_stretch()
                    .child(self.metric(
                        "营业进度",
                        format!("第 {} 晚", bbq::grouped(number(&c["n"]) + 1)),
                        "moon",
                    ))
                    .child(self.metric("现金余额", bbq::yuan(number(&c["cash"])), "wallet"))
                    .child(self.metric("分店数量", format!("{} 家", c["branches"]), "store"))
                    .child(self.metric("口碑", format!("{} / 100", c["rep"]), "star")),
            )
            .child(row().items_stretch().gap(px(15.)).child(form).child(side))
    }
    fn detail(&self, s: &Snapshot, cx: &Cx) -> Div {
        let c = &s.doc["slots"][self.slot.to_string()]["career"];
        let n = number(&c["branches"]) as usize;
        let mut branches = panel().child(
            row()
                .child(strong(format!("分店经营  ·  {n} 家")))
                .child(space())
                .child(btn("返回编辑", "arrow-left", Act::Tab(0), false, cx)),
        );
        for (i, name) in bbq::BRANCHES.iter().take(n).enumerate() {
            let earned = bbq::int(&c["branchEarned"][i])
                .map(bbq::yuan)
                .unwrap_or_else(|| "—".into());
            branches = branches.child(
                row()
                    .gap_2()
                    .child(ic("store", 15., GRAY))
                    .child(txt(name))
                    .child(sub(format!("等级 {}", number(&c["branchLv"][i]))))
                    .child(space())
                    .child(sub("累计收益"))
                    .child(strong(earned)),
            )
        }
        let rows = s.rows(self.slot);
        let mut content = panel()
            .child(strong(format!("经营流水  ·  {} 条", rows.len())))
            .child(
                row().children(["营业晚数", "接待人数", "营业额", "利润"].map(|l| sub(l).flex_1())),
            );
        for v in rows.iter().rev().skip(self.page * 50).take(50) {
            let amount = |k: &str| bbq::int(&v[k]).map(bbq::yuan).unwrap_or_else(|| "—".into());
            content = content.child(line()).child(
                row().children(
                    [
                        text(&v["n"]),
                        text(&v["served"]),
                        amount("rev"),
                        amount("profit"),
                    ]
                    .map(|t| txt(t).flex_1()),
                ),
            )
        }
        col()
            .gap_3()
            .flex_shrink_0()
            .child(branches)
            .child(self.pages(rows.len(), cx))
            .child(content)
    }
    fn pages(&self, n: usize, cx: &Cx) -> Div {
        let total = n.div_ceil(50).max(1);
        row()
            .gap_2()
            .child(sub(format!("共 {n} 条")))
            .child(space())
            .when(self.page > 0, |e| {
                e.child(ghost("prev", "arrow-left", Act::Page(self.page - 1), cx))
            })
            .child(sub(format!("{} / {total}", self.page + 1)))
            .when(self.page + 1 < total, |e| {
                e.child(ghost("next", "arrow-right", Act::Page(self.page + 1), cx))
            })
    }
    fn explorer(&self, o: &Opened, w: &Window, cx: &Cx) -> Div {
        let q = value(&self.find, cx).to_lowercase();
        let matches = self
            .raw
            .iter()
            .filter(|(p, v)| p.to_lowercase().contains(&q) || v.to_lowercase().contains(&q))
            .collect::<Vec<_>>();
        let mut box_ = panel()
            .gap(px(8.))
            .child(
                row()
                    .gap_3()
                    .child(strong(
                        if o.snap.is_some()
                            || self.game().ui.is_some()
                            || self.game().invalid.is_some()
                        {
                            "原始字段 · 只读"
                        } else {
                            "通用 JSON 编辑器"
                        },
                    ))
                    .child(div().flex_1().child(input(&self.find, "search", w, cx)))
                    .child(btn(
                        "复制 JSON",
                        "copy",
                        Act::Copy(o.doc().to_string()),
                        false,
                        cx,
                    )),
            )
            .child(self.pages(matches.len(), cx));
        if self.raw.len() >= 30000 {
            box_ = box_.child(sub("列表只展示前 30,000 个字段，可复制完整 JSON。"))
        }
        for (p, v) in matches.into_iter().skip(self.page * 50).take(50) {
            let actual = o.doc().pointer(p).unwrap();
            let shown = self.changes.get(p).map(text).unwrap_or_else(|| v.clone());
            let editable = o.snap.is_none()
                && self.game().ui.is_none()
                && self.game().invalid.is_none()
                && !actual.is_null()
                && !actual.is_object()
                && !actual.is_array()
                && text(actual).len() <= 350
                && !v.contains('\n');
            box_ = box_.child(line()).child(
                row()
                    .h(px(28.))
                    .gap_2()
                    .child(
                        txt(if p.is_empty() { "/" } else { p })
                            .font_family("Consolas")
                            .text_size(px(13.))
                            .flex_1(),
                    )
                    .child(txt(&shown).w(relative(0.38)).text_color(rgb(
                        if self.changes.contains_key(p) {
                            AMBER
                        } else {
                            GREEN
                        },
                    )))
                    .when(editable, |r| {
                        r.child(ghost(
                            &format!("edit{p}"),
                            "pencil",
                            Act::Open(Dialog::Edit(p.clone())),
                            cx,
                        ))
                    })
                    .child(ghost(
                        &format!("copy{p}"),
                        "copy",
                        Act::Copy(
                            self.changes
                                .get(p)
                                .map(text)
                                .unwrap_or_else(|| text(actual)),
                        ),
                        cx,
                    )),
            )
        }
        box_
    }

    fn blank(&self, cx: &Cx) -> Div {
        let mut b = col()
            .gap(px(14.))
            .items_center()
            .justify_center()
            .p(px(30.))
            .min_h(px(320.))
            .border_1()
            .border_color(rgb(EDGE))
            .rounded(px(12.))
            .flex_shrink_0()
            .child(
                row()
                    .size(px(50.))
                    .rounded(px(15.))
                    .bg(rgb(FAINT))
                    .justify_center()
                    .child(ic("database", 23., INK)),
            );
        if !self.partial.records.is_empty() {
            let missing = self.partial.missing().unwrap_or_default();
            b = b
                .child(
                    strong(format!(
                        "已收到 {} 条，等待拼接",
                        self.partial.records.len()
                    ))
                    .text_size(px(17.)),
                )
                .child(sub(format!(
                    "还缺 {} 条，先补充 {}",
                    missing.len(),
                    missing
                        .iter()
                        .take(5)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("、")
                )))
                .child(paragraph(
                    "可继续粘贴或导入剩余响应。连接 Maker 后，点击查询存档可重新读取完整版本。",
                ))
                .child(
                    row()
                        .gap_2()
                        .child(btn("清空分块", "x", Act::ClearParts, false, cx))
                        .child(btn("继续粘贴", "clipboard-paste", Act::Paste, true, cx)),
                );
        } else {
            b = b
                .child(
                    strong(if self.game().bbq() {
                        "查询玩家的经营进度"
                    } else if self.game().ui.is_some() {
                        "已加载游戏专属界面"
                    } else {
                        "通用存档编辑器"
                    })
                    .text_size(px(17.)),
                )
                .child(paragraph(if self.game().bbq() {
                    "填写 UID 自动查找最新记录，或导入本机 BQ1 文件。"
                } else if self.game().ui.is_some() {
                    "输入 UID 查询，或导入本地 JSON 查看专属存档面板。"
                } else {
                    "可手填 Key 直接查询。需要专属面板时，将右上角的适配 Prompt 发给项目里的 AI 助手。"
                }))
                .child(
                    row()
                        .gap_2()
                        .child(btn("选择文件", "folder-open", Act::PickFile, true, cx))
                        .when(self.game().bbq() || self.game().ui.is_some(), |r| {
                            r.child(btn("查看示例", "eye", Act::Sample, false, cx))
                        }),
                );
        }
        b
    }
    fn bar(&self, cx: &Cx) -> Div {
        let count = self.diff(cx).len();
        let mut r = row()
            .gap(px(10.))
            .h(px(60.))
            .px(px(26.))
            .flex_shrink_0()
            .border_t_1()
            .border_color(rgb(EDGE));
        if let Some(j) = &self.job {
            return r
                .child(ic("cloud-download", 16., GREEN))
                .child(strong(j.status.lock().unwrap().clone()))
                .child(space())
                .child(btn("取消", "x", Act::Stop, false, cx));
        }
        if !self.info.is_empty() {
            r = r.child(ic("circle-check", 15., GREEN));
            if self.last_file.is_some() && self.info.contains("文件位置") {
                r = r.child(
                    click("locate", Act::Reveal, cx).child(sub(&self.info).text_color(rgb(GREEN))),
                )
            } else {
                r = r.child(sub(&self.info))
            }
        } else if let Some(d) = &self.doc {
            r = r
                .child(ic("shield-check", 16., GREEN))
                .child(sub(if let Some(s) = &d.snap {
                    format!(
                        "BQ1 v{}   ·   {:.1} KB   ·   {}",
                        s.doc["version"],
                        s.raw.len() as f64 / 1024.,
                        if d.sample {
                            "本地演示"
                        } else if d.head.is_some() {
                            "内外校验通过"
                        } else {
                            "正文校验通过"
                        }
                    )
                } else {
                    "JSON · 本地编辑".into()
                }))
        } else {
            r = r
                .child(ic("hard-drive", 16., GRAY))
                .child(sub("本地工作区"))
        }
        r = r.child(space());
        if let Some(o) = &self.doc {
            if count > 0 {
                r = r
                    .child(tag(&format!("{count} 项修改"), AMBER, 0xfff4de))
                    .child(btn("还原", "undo-2", Act::Open(Dialog::Reset), false, cx))
            }
            r = r.child(btn(
                if o.sample {
                    "预览修改"
                } else {
                    "检查并导出"
                },
                "file-check-2",
                Act::Open(Dialog::Diff),
                true,
                cx,
            ))
        }
        r
    }
    fn dialog(&self, w: &Window, cx: &Cx) -> Div {
        let mut body = col().gap(px(14.)).flex_shrink_0();
        let mut foot = row().gap_2().justify_end().flex_shrink_0();
        let title = match &self.modal {
            Dialog::None => return div(),
            Dialog::Connect => {
                body=body.child(paragraph("在 Maker 后台打开「存档管理」，查询任意一条自己的记录。进入浏览器开发者工具的网络面板，选中 saves 请求，复制为 cURL。"))
     .child(paragraph("仅将授权令牌保存到当前用户的 Windows 凭据管理器。下次启动自动复用，失效时再更新。不会执行命令或保存完整 Cookie。"))
     .child(row().gap_2().child(ic("lock-keyhole",15.,GREEN)).child(sub("只向 maker.taptap.cn 发送存档读取请求")));
                foot = foot
                    .when(self.session.is_some(), |e| {
                        e.child(btn("移除会话", "unplug", Act::Logout, false, cx))
                    })
                    .child(btn("从文件读取", "file-input", Act::LinkFile, false, cx))
                    .child(btn("粘贴 cURL", "clipboard-paste", Act::Link, true, cx));
                if self.expired {
                    "会话已失效，请更新"
                } else if self.session.is_some() {
                    "更新 Maker 会话"
                } else {
                    "连接 Maker"
                }
            }
            Dialog::Keys => {
                if self.game().bbq() {
                    body = body
                        .child(
                            row()
                                .gap_2()
                                .child(btn(
                                    "自动 · 4 份主档",
                                    "database",
                                    Act::Auto(false),
                                    false,
                                    cx,
                                ))
                                .child(btn(
                                    "自动 · 7 份历史",
                                    "history",
                                    Act::Auto(true),
                                    false,
                                    cx,
                                )),
                        )
                        .child(sub("自动模式按顺序查询，加载最新记录后可切换版本。"));
                } else if self.game().keys.is_empty() {
                    body=body.child(paragraph("此项目未配置存档 Key。可以直接填写完整 Key，或在项目 source/save-studio.json 中注册。"))
                }
                for (label, keys) in [
                    ("主存档", &self.game().keys),
                    ("历史备份", &self.game().history),
                ] {
                    if keys.is_empty() {
                        continue;
                    }
                    body = body.child(sub(label));
                    for group in keys.chunks(3) {
                        let mut r = row().gap_2();
                        for k in group {
                            r = r.child(
                                click(k, Act::Key(k.clone()), cx)
                                    .flex_1()
                                    .border_1()
                                    .border_color(rgb(EDGE))
                                    .h(px(35.))
                                    .justify_center()
                                    .child(txt(k).font_family("Consolas")),
                            )
                        }
                        body = body.child(r)
                    }
                }
                "选择存档 Key"
            }
            Dialog::Versions => {
                for h in &self.heads {
                    let active = self.doc.as_ref().is_some_and(|o| o.origin == h.key);
                    body = body.child(
                        click(format!("v{}", h.key), Act::Lookup(h.key.clone()), cx)
                            .p_3()
                            .border_1()
                            .border_color(rgb(EDGE))
                            .when(active, |e| e.bg(rgb(FAINT)))
                            .child(col().gap_1().child(strong(h.info())).child(sub(format!(
                                "{}   ·   {} 个分块",
                                stamp(h),
                                h.value["chunks"]
                            ))))
                            .child(space())
                            .child(ic(
                                if active { "check" } else { "chevron-right" },
                                17.,
                                GRAY,
                            )),
                    )
                }
                "切换存档版本"
            }
            Dialog::Project => {
                body = body.child(paragraph(
                    "每次选择一个项目。移除游戏只会取消本机登记，项目文件和存档都会保留。",
                ));
                if self.library.projects.is_empty() {
                    body = body.child(sub("还没有添加游戏。请选择单个项目文件夹。"));
                }
                for item in &self.library.projects {
                    let active = self.games.iter().find(|g| g.project_id == item.bind.uuid);
                    let badge = match active {
                        None => tag("未显示", AMBER, 0xfff4de),
                        Some(g) if g.invalid.is_some() => tag("配置错误", AMBER, 0xfff4de),
                        Some(g) if g.ui.is_some() => tag("已适配", GREEN, 0xe4f6ef),
                        _ => tag("通用 JSON", GRAY, FAINT),
                    };
                    let id = &item.bind.uuid;
                    body = body.child(line()).child(
                        col()
                            .gap_1()
                            .child(
                                row()
                                    .gap_2()
                                    .child(strong(&item.title).flex_1())
                                    .child(badge)
                                    .child(
                                        click(
                                            format!("forget-{id}"),
                                            Act::Open(Dialog::Remove(id.clone())),
                                            cx,
                                        )
                                        .px_2()
                                        .h(px(27.))
                                        .text_color(rgb(0xb91c1c))
                                        .child("移除"),
                                    ),
                            )
                            .child(sub(item.path.display()))
                            .when(!item.warning.is_empty(), |d| {
                                d.child(paragraph(&item.warning).text_color(rgb(AMBER)))
                            }),
                    );
                }
                foot = foot
                    .when(!self.library.projects.is_empty(), |d| {
                        d.child(btn("核对上架状态", "refresh-cw", Act::Refresh, false, cx))
                    })
                    .child(btn("添加游戏", "plus", Act::AddGame, true, cx));
                "游戏库管理"
            }
            Dialog::Remove(id) => {
                if let Some(item) = self.library.projects.iter().find(|p| &p.bind.uuid == id) {
                    body=body.child(strong(&item.title)).child(sub(item.path.display())).child(sub(&item.bind.uuid).font_family("Consolas"))
                        .child(paragraph("仅移除本机游戏库中的登记。项目目录、适配文件和所有玩家存档都会保留，之后可以重新添加。"));
                }
                foot = foot
                    .child(btn("取消", "", Act::Open(Dialog::Project), false, cx))
                    .child(btn("确认移除", "minus", Act::Forget(id.clone()), true, cx));
                "从游戏库移除？"
            }
            Dialog::Diff => {
                if let Some(o) = &self.doc {
                    let changes = self.diff(cx);
                    body = body.child(strong(format!(
                        "{}  ·  {}  ·  {} 项修改",
                        self.game().title.split('：').next().unwrap_or(""),
                        o.origin,
                        changes.len()
                    )));
                    if !o.uid.is_empty() {
                        body = body.child(sub(format!("玩家 UID  {}", o.uid)))
                    }
                    if changes.is_empty() {
                        body = body.child(paragraph("当前没有修改。导出的副本将保留原始内容。"))
                    }
                    for (label, from, to) in &changes {
                        body = body.child(
                            row()
                                .gap_3()
                                .child(txt(label).flex_1())
                                .child(sub(from).max_w(px(140.)))
                                .child(ic("arrow-right", 14., GRAY))
                                .child(strong(to).max_w(px(140.)).text_color(rgb(GREEN))),
                        )
                    }
                    if o.snap.is_some() && changes.iter().any(|(p, _, _)| p.contains("现金")) {
                        body = body.child(sub("现金按分保存，存在账本时同步校正期初现金。"))
                    }
                    let check = if o.sample && o.snap.is_none() {
                        self.game()
                            .ui
                            .as_ref()
                            .context("缺少适配定义")
                            .and_then(|ui| ui.check_changes(o.doc(), &self.changes))
                    } else if o.sample {
                        (|| -> Result<()> {
                            let mut copy = o.doc().clone();
                            let c = &mut copy["slots"]["1"]["career"];
                            *c = bbq::edited(
                                c,
                                &self.forms[0]
                                    .iter()
                                    .map(|f| value(f, cx))
                                    .collect::<Vec<_>>(),
                            )?;
                            bbq::validate(&copy)
                        })()
                    } else {
                        self.encoded(cx, false).map(|_| ())
                    };
                    match check {
                        Ok(()) => {
                            body = body.child(paragraph(if o.sample {
                                "示例字段校验通过。示例仅供体验，请加载真实存档后再导出。"
                            } else {
                                "文件校验通过。将另存为本地副本，不会修改原件或写入云端。"
                            }));
                            if !o.sample {
                                foot = foot.child(btn(
                                    "另存副本",
                                    "download",
                                    Act::Save(false),
                                    true,
                                    cx,
                                ))
                            }
                        }
                        Err(e) => {
                            body = body.child(paragraph(format!("{e:#}")).text_color(rgb(0xb91c1c)))
                        }
                    }
                }
                foot = foot.child(btn("返回编辑", "arrow-left", Act::Close, false, cx));
                "确认修改"
            }
            Dialog::Edit(p) => {
                if let Some(field) = self.game().ui.as_ref().and_then(|ui| ui.editor(p)) {
                    body = body.child(
                        row()
                            .child(strong(field.label()))
                            .child(space())
                            .child(sub(field.edit_hint())),
                    );
                }
                body = body
                    .child(paragraph(p))
                    .child(input(&self.edit, "pencil", w, cx))
                    .child(sub("保留原始类型。仅修改此字段，不会写入云端。"));
                foot = foot
                    .child(btn("取消", "", Act::Close, false, cx))
                    .child(btn("应用修改", "check", Act::Patch, true, cx));
                "编辑字段"
            }
            Dialog::Error(e) => {
                body = body.child(paragraph(e));
                foot = foot.child(btn("知道了", "", Act::Close, true, cx));
                "操作提示"
            }
            Dialog::Exit | Dialog::Reset => {
                let exit = self.modal == Dialog::Exit;
                body = body.child(paragraph(
                    "本地修改尚在编辑器中，放弃后将无法找回。已导出的文件不受影响。",
                ));
                foot = foot
                    .child(btn("继续编辑", "", Act::Close, false, cx))
                    .child(btn(
                        if exit {
                            "放弃并退出"
                        } else {
                            "还原修改"
                        },
                        "",
                        if exit { Act::Exit } else { Act::Reset },
                        true,
                        cx,
                    ));
                "放弃本地修改？"
            }
        };
        let dialog = col()
            .w(px(510.))
            .max_h(relative(0.88))
            .p(px(23.))
            .gap(px(20.))
            .rounded(px(13.))
            .bg(rgb(PAPER))
            .shadow_lg()
            .occlude()
            .child(
                row()
                    .flex_shrink_0()
                    .child(strong(title).text_size(px(18.)))
                    .child(space())
                    .child(ghost("close", "x", Act::Close, cx)),
            )
            .child(
                col()
                    .min_h_0()
                    .id("dialog-body")
                    .overflow_y_scroll()
                    .child(body),
            )
            .child(foot);
        row()
            .absolute()
            .inset_0()
            .size_full()
            .bg(rgba(0x09090b59))
            .justify_center()
            .occlude()
            .child(dialog)
    }
}
impl Render for Studio {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let narrow = w.viewport_size().width < px(1120.);
        if self.games.is_empty() && self.offline.is_none() {
            return row()
                .size_full()
                .relative()
                .font_family("Microsoft YaHei UI")
                .text_size(px(13.))
                .text_color(rgb(INK))
                .bg(rgb(PAPER))
                .track_focus(&self.focus)
                .child(self.side(w, cx))
                .child(
                    col()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap_4()
                        .child(
                            row()
                                .size(px(54.))
                                .rounded(px(14.))
                                .bg(rgb(0xe4f6ef))
                                .justify_center()
                                .child(ic("layers-3", 29., GREEN)),
                        )
                        .child(
                            strong(if self.syncing {
                                "正在核对上架状态"
                            } else if self.library.projects.is_empty() {
                                "添加第一款游戏"
                            } else {
                                "暂时没有可显示的游戏"
                            })
                            .text_size(px(23.)),
                        )
                        .child(sub(if self.library.projects.is_empty() {
                            "选择一个 Maker 项目或 TTM 工作区。只会添加已上架且绑定匹配的游戏。"
                        } else {
                            "请在游戏库管理中查看项目路径、CLI 登录和上架核验结果。"
                        }))
                        .when(!self.syncing, |e| {
                            e.child(
                                row()
                                    .gap_3()
                                    .child(btn(
                                        "选择项目目录",
                                        "folder-open",
                                        Act::AddGame,
                                        true,
                                        cx,
                                    ))
                                    .when(!self.library.projects.is_empty(), |d| {
                                        d.child(btn(
                                            "管理游戏",
                                            "settings-2",
                                            Act::Open(Dialog::Project),
                                            false,
                                            cx,
                                        ))
                                    }),
                            )
                        })
                        .child(
                            col()
                                .w(px(490.))
                                .mt_4()
                                .p_4()
                                .rounded(px(10.))
                                .border_1()
                                .border_color(rgb(EDGE))
                                .gap_3()
                                .child(strong("如何生成专属存档面板？"))
                                .child(row().gap_2().child(ic("copy", 15., GRAY)).child(txt(
                                    "复制右上角的适配 Prompt，粘贴给项目里的 AI 助手。",
                                )))
                                .child(row().gap_2().child(ic("file-json", 15., GRAY)).child(txt(
                                    "助手生成 save-studio.json，你无需手写 Key 或界面。",
                                )))
                                .child(
                                    row()
                                        .gap_2()
                                        .child(ic("eye", 15., GRAY))
                                        .child(txt("可先离线预览，再在游戏页点击「重载适配」。")),
                                ),
                        )
                        .child(sub(
                            "还没有项目？用「预览适配」打开 samples 里的 .adapter.json 即可体验。",
                        )),
                )
                .child(
                    row()
                        .absolute()
                        .right(px(22.))
                        .top(px(14.))
                        .child(self.adapter_buttons(cx)),
                )
                .when(!self.info.is_empty(), |e| {
                    e.child(sub(&self.info).absolute().bottom(px(22.)).right(px(24.)))
                })
                .when(self.modal != Dialog::None, |e| e.child(self.dialog(w, cx)));
        }
        let mut content = col()
            .id("work")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(if narrow { 18. } else { 27. }))
            .py(px(16.))
            .gap(px(12.))
            .child(self.search(w, cx))
            .child(line());
        if let Some(j) = &self.job {
            content = content.child(
                col()
                    .justify_center()
                    .items_center()
                    .gap_3()
                    .h(px(275.))
                    .child(ic("cloud-download", 27., GREEN))
                    .child(strong(j.status.lock().unwrap().clone()))
                    .child(sub("正在核对玩家、存档版本与分块完整性")),
            );
        } else if let Some(o) = &self.doc {
            content = content.child(self.title(o, cx));
            if let Some(s) = &o.snap {
                content = content.child(self.tabs(s, cx));
                if self.tab == 0 {
                    content = content.child(self.editor(s, w, cx))
                }
                if self.tab == 1 {
                    content = content.child(self.detail(s, cx))
                }
            }
            if o.snap.is_none() && self.game().ui.is_some() {
                content = content.child(
                    row()
                        .gap_2()
                        .child(btn(
                            "可视化",
                            "sliders-horizontal",
                            Act::Tab(3),
                            self.tab == 3,
                            cx,
                        ))
                        .child(btn("原始数据", "code-xml", Act::Tab(2), self.tab == 2, cx))
                        .child(space())
                        .child(sub(if o.sample {
                            "使用适配文件中的示例数据"
                        } else {
                            "仅允许编辑已声明字段"
                        })),
                )
            }
            if self.tab == 3 {
                content = content.child(self.view_data(o, cx))
            }
            if self.tab == 2 {
                content = content.child(self.explorer(o, w, cx))
            }
        } else {
            content = content.child(self.blank(cx))
        }
        let main = col()
            .flex_1()
            .h_full()
            .child(self.top(cx))
            .child(content)
            .child(self.bar(cx));
        let hidden = if narrow { !self.fold } else { self.fold };
        row()
            .size_full()
            .relative()
            .font_family("Microsoft YaHei UI")
            .text_size(px(13.))
            .text_color(rgb(INK))
            .bg(rgb(PAPER))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                let k = e.keystroke.key.as_str();
                let ctrl = e.keystroke.modifiers.control;
                if k == "escape" {
                    s.act(Act::Close, w, cx)
                } else if s.modal == Dialog::None {
                    if k == "tab" {
                        if e.keystroke.modifiers.shift {
                            w.focus_prev(cx)
                        } else {
                            w.focus_next(cx)
                        }
                    } else if k == "enter"
                        && (s.uid.focus_handle(cx).is_focused(w)
                            || s.key.focus_handle(cx).is_focused(w))
                    {
                        s.act(Act::Query, w, cx)
                    } else if ctrl {
                        match k {
                            "l" => s.act(Act::SearchFocus, w, cx),
                            "o" => s.act(Act::PickFile, w, cx),
                            "s" if s.doc.is_some() => s.act(Act::Open(Dialog::Diff), w, cx),
                            _ => {}
                        }
                    }
                } else if k == "enter" && matches!(s.modal, Dialog::Edit(_)) {
                    s.act(Act::Patch, w, cx)
                }
            }))
            .when(!hidden, |e| e.child(self.side(w, cx)))
            .child(main)
            .when(self.modal != Dialog::None, |e| e.child(self.dialog(w, cx)))
    }
}
