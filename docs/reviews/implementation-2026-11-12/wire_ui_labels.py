from pathlib import Path
p = Path('C:/github/hypermedia-production/crates/asset-production-vibe/src/layout_ops/sheet_render.rs')
s = p.read_text()
s = s.replace('fields(a, &["layout", "theme", "scale"])?;', 'fields(a, &["layout", "theme", "scale", "font"])?;')
s = s.replace('self.parse_render_inputs(a, true)?;', 'self.parse_render_inputs(a, true)?;\n        let labels = self.ui_label_outlines(a, &boxes, &theme)?;')
s = s.replace('self.parse_render_inputs(a, false)?;', 'self.parse_render_inputs(a, false)?;\n        let labels = self.ui_label_outlines(a, &boxes, &theme)?;')
s = s.replace('for b in &boxes {', 'for (label_index, b) in boxes.iter().enumerate() {')
start = s.index('                    if !b.label.is_empty() {')
end = s.index('\n                }\n            },', start)
s = s[:start] + '''                    if let Some(label) = &labels[label_index] {
                        let transform = kurbo::Affine::scale(scale);
                        let c = label.color;
                        let brush = peniko::Color::from_rgba8(c[0], c[1], c[2], c[3]);
                        scene.push_clip_layer(peniko::Fill::NonZero, transform, &label.clip);
                        if label.stroke_width > 0.0 {
                            let stroke = kurbo::Stroke::new(label.stroke_width)
                                .with_caps(kurbo::Cap::Round).with_join(kurbo::Join::Round);
                            scene.stroke(&stroke, transform, brush, None, &label.path);
                        } else {
                            scene.fill(peniko::Fill::NonZero, transform, brush, None, &label.path);
                        }
                        scene.pop_layer();
                    }''' + s[end:]
start = s.index('            if !b.label.is_empty() {')
end = s.index('\n            svg.push_str("  </g>', start)
s = s[:start] + r'''            if let Some(label) = &labels[label_index] {
                let clip_id = format!("synth-label-clip-{label_index}");
                let c = label.clip;
                let css = rgba_css(label.color);
                let (fill, stroke) = if label.stroke_width > 0.0 {
                    ("none", css.as_str())
                } else { (css.as_str(), "none") };
                svg.push_str(&format!(
                    "    <defs><clipPath id=\"{clip_id}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath></defs>\n",
                    c.x0, c.y0, c.width(), c.height()));
                svg.push_str(&format!(
                    "    <path role=\"img\" aria-label=\"{}\" d=\"{}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" clip-path=\"url(#{clip_id})\"><title>{}</title></path>\n",
                    xml_escape(&b.label), label.path.to_svg(), label.stroke_width, xml_escape(&b.label)));
            }
''' + s[end:]
insert = s.index('    fn parse_render_inputs(')
s = s[:insert] + '''    fn ui_label_outlines(
        &mut self, a: &Args, boxes: &[LayoutBox], theme: &ThemeTokens,
    ) -> Result<Vec<Option<super::label_outline::LabelOutline>>, String> {
        let text_bytes: usize = boxes.iter().map(|b| b.label.len()).sum();
        if boxes.len() > 1024 || text_bytes > 16384 {
            return Err("UI labels exceed 1024 boxes or 16384 UTF-8 bytes".into());
        }
        self.charge(text_bytes * 256 + 1024, text_bytes * 2048 + 4096)?;
        let font = match a.get("font") {
            Some(value) => {
                let key = text(value)?;
                let input = self.inputs.iter().find(|r| r.key == key)
                    .ok_or_else(|| format!("Missing retained UI font input: {key}"))?;
                Some(input.bytes.as_slice())
            }
            None => None,
        };
        super::label_outline::shape_labels(boxes, theme, font)
    }

''' + s[insert:]
p.write_text(s)
p = Path('C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/morphisms_03.rs')
s = p.read_text()
s = s.replace('arguments: "layout: solved layout record, theme: bound theme record, title=\\"\\", show_labels=true",', 'arguments: "layout: solved layout record, theme?: bound theme record, scale?: 0.1..2, font?: retained static OpenType input key; shared glyph outlines in raster and SVG",')
s = s.replace('arguments: "layout: solved layout record, theme: bound theme record, title=\\"\\"",', 'arguments: "layout: solved layout record, theme?: bound theme record, scale?: 0.1..2, font?: retained static OpenType input key; text preserved as accessible path labels",')
p.write_text(s)
