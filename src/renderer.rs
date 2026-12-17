// GPUI renderer for a validated local A2UI component catalog.
use maker_save_studio::surface::{FieldType, Format, Kind, Ui, show};
impl Studio {
    fn render_manifest(&self, ui: &Ui, source: &V, cx: &Cx) -> Div {
        if let Err(e) = ui.check_data(source) {
            return panel()
                .child(
                    row()
                        .gap_2()
                        .child(ic("circle-alert", 17., AMBER))
                        .child(strong("当前存档与适配定义不匹配")),
                )
                .child(paragraph(format!("{e:#}")))
                .child(sub("已暂停表单编辑。可查看原始数据并调整适配文件。"));
        }
        self.render_node(ui, "root", source, cx)
    }
    fn render_node(&self, ui: &Ui, id: &str, doc: &V, cx: &Cx) -> Div {
        let node = ui.node(id);
        let p = node.binding().unwrap_or_default();
        let current = self
            .changes
            .get(p)
            .or_else(|| doc.pointer(p))
            .unwrap_or(&V::Null);
        let label = node.label();
        match node {
            Kind::Column { children } => col()
                .gap(px(14.))
                .flex_shrink_0()
                .children(children.iter().map(|c| self.render_node(ui, c, doc, cx))),
            Kind::Row { children } => row().items_stretch().flex_shrink_0().gap(px(13.)).children(
                children
                    .iter()
                    .map(|c| col().flex_1().child(self.render_node(ui, c, doc, cx))),
            ),
            Kind::Card { title, children } => panel()
                .p(px(17.))
                .gap(px(13.))
                .child(strong(title).text_size(px(16.)))
                .children(children.iter().map(|c| self.render_node(ui, c, doc, cx))),
            Kind::Text { text } => paragraph(text).flex_shrink_0(),
            Kind::Metric { unit, format, .. } => {
                let s = show(current, *format);
                let glyph = match format {
                    Format::Boolean => "circle-check",
                    Format::Count => "layers-3",
                    Format::Cents => "wallet",
                    Format::Percent => "chart-line",
                    Format::DateTime => "clock-3",
                    _ => "database",
                };
                self.metric(label, format!("{s} {unit}"), glyph)
                    .flex_none()
                    .min_h(px(86.))
            }
            Kind::Progress { max, .. } => {
                let n = current.as_f64().unwrap_or(0.);
                let frac = (n / *max).clamp(0., 1.) as f32;
                col()
                    .gap(px(9.))
                    .px_1()
                    .py_2()
                    .flex_shrink_0()
                    .child(
                        row()
                            .child(strong(label))
                            .child(space())
                            .child(sub(format!("{n} / {max}"))),
                    )
                    .child(
                        div()
                            .h(px(8.))
                            .w_full()
                            .bg(rgb(FAINT))
                            .rounded_full()
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(frac))
                                    .bg(rgb(0x159776))
                                    .rounded_full(),
                            ),
                    )
            }
            Kind::Field { kind, .. } => {
                let bool_field = *kind == FieldType::Boolean;
                let changed = self.changes.contains_key(p);
                let hint = node.edit_hint();
                let mut control = click(
                    format!("bound-{id}"),
                    if bool_field {
                        Act::Toggle(p.into())
                    } else {
                        Act::Open(Dialog::Edit(p.into()))
                    },
                    cx,
                )
                .px_3()
                .gap_2()
                .h(px(38.))
                .border_1()
                .border_color(rgb(if changed { GREEN } else { EDGE }))
                .child(txt(show(
                    current,
                    if bool_field {
                        Format::Boolean
                    } else {
                        Format::Plain
                    },
                )))
                .child(space());
                if bool_field {
                    let on = current == true;
                    control = control.child(
                        row()
                            .w(px(34.))
                            .h(px(19.))
                            .px(px(3.))
                            .rounded_full()
                            .bg(rgb(if on { GREEN } else { 0xb4b4bb }))
                            .when(on, |r| r.justify_end())
                            .child(div().size(px(13.)).rounded_full().bg(rgb(PAPER))),
                    )
                } else {
                    control = control.child(ic("pencil", 14., GRAY))
                }
                col()
                    .gap(px(7.))
                    .flex_shrink_0()
                    .child(
                        row()
                            .gap_1()
                            .child(txt(label))
                            .when(changed, |d| {
                                d.child(div().size(px(6.)).rounded_full().bg(rgb(AMBER)))
                            })
                            .child(space())
                            .child(sub(hint)),
                    )
                    .child(control)
            }
            Kind::Table { columns, limit, .. } => {
                let values = current.as_array().map(|a| a.as_slice()).unwrap_or_default();
                let rows = &values[values.len().saturating_sub(*limit)..];
                let mut table = panel()
                    .gap(px(10.))
                    .child(
                        row()
                            .child(strong(label).text_size(px(15.)))
                            .child(space())
                            .child(sub(format!("显示 {} / {} 条", rows.len(), values.len()))),
                    )
                    .child(
                        row()
                            .gap(px(10.))
                            .children(columns.iter().map(|c| sub(&c.label).flex_1())),
                    );
                for (i, r) in rows.iter().enumerate() {
                    let idx = values.len() - rows.len() + i;
                    table =
                        table
                            .child(line())
                            .child(row().gap(px(10.)).children(columns.iter().map(|c| {
                                let v = self
                                    .changes
                                    .get(&format!("{p}/{idx}{}", c.path))
                                    .or_else(|| r.pointer(&c.path))
                                    .unwrap_or(&V::Null);
                                txt(show(v, c.format)).flex_1()
                            })));
                }
                table.when(rows.is_empty(), |e| e.child(sub("暂无记录")))
            }
            Kind::BarChart {
                y, limit, format, ..
            } => {
                let a = current.as_array().map(|a| a.as_slice()).unwrap_or_default();
                let rows = &a[a.len().saturating_sub(*limit)..];
                let nums = rows
                    .iter()
                    .enumerate()
                    .filter_map(|(i, r)| {
                        let idx = a.len() - rows.len() + i;
                        self.changes
                            .get(&format!("{p}/{idx}{y}"))
                            .or_else(|| r.pointer(y))
                    })
                    .collect::<Vec<_>>();
                let range = nums
                    .iter()
                    .filter_map(|v| v.as_f64())
                    .map(f64::abs)
                    .fold(0.0f64, f64::max);
                let negative = nums.iter().any(|v| v.as_f64().unwrap_or_default() < 0.);
                let mut graph = row().h(px(82.)).items_end().gap(px(6.));
                for v in &nums {
                    let n = v.as_f64().unwrap_or_default();
                    let h = if range == 0. {
                        0.
                    } else {
                        n.abs() / range * if negative { 40. } else { 80. }
                    };
                    let bar = div()
                        .w_full()
                        .rounded(px(3.))
                        .bg(rgb(if n < 0. { 0xe47273 } else { 0x199877 }))
                        .h(px(h as f32));
                    graph = graph.child(col().relative().flex_1().h_full().justify_end().child(
                        if negative {
                            if n < 0. {
                                bar.absolute().top(px(41.))
                            } else {
                                bar.absolute().bottom(px(41.))
                            }
                        } else {
                            bar
                        },
                    ));
                }
                let mut chart = panel().gap_2().child(
                    row()
                        .child(strong(label).text_size(px(15.)))
                        .child(space())
                        .child(sub(format!("最近 {} 条", nums.len()))),
                );
                if let (Some(start), Some(end)) = (nums.first(), nums.last()) {
                    chart = chart.child(graph).child(
                        row()
                            .child(sub(format!("首条  {}", show(start, *format))))
                            .child(space())
                            .child(sub(format!("末条  {}", show(end, *format)))),
                    )
                } else {
                    chart = chart.child(sub("暂无记录"))
                }
                chart
            }
        }
    }
    fn adapter_buttons(&self, cx: &Cx) -> Div {
        row()
            .gap_2()
            .flex_shrink_0()
            .child(btn("预览适配", "eye", Act::Adapter, false, cx))
            .child(btn("复制适配 Prompt", "copy", Act::Prompt, true, cx))
    }
    fn view_data(&self, o: &Opened, cx: &Cx) -> Div {
        let Some(ui) = &self.game().ui else {
            return sub("请载入有效的适配文件");
        };
        if let Some(s) = &o.snap {
            let source = &s.doc["slots"][self.slot.to_string()];
            if source["career"]["hist"].is_array() {
                return self.render_manifest(ui, source, cx);
            }
            let mut copy = source.clone();
            copy["career"]["hist"] = V::Array(
                s.rows(self.slot)
                    .iter()
                    .rev()
                    .take(50)
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect(),
            );
            self.render_manifest(ui, &copy, cx)
        } else {
            self.render_manifest(ui, o.doc(), cx)
        }
    }
}
