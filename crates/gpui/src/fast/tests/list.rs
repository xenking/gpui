use crate::{
    AppContext, Context, Element, IntoElement, ListAlignment, ListOffset, ListState, Render,
    Styled, TestAppContext, VisualTestContext, Window, div, list, point, px, size,
};

struct Rows(ListState, [f32; 2]);

impl Render for Rows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let [top, bottom] = self.1;
        list(self.0.clone(), |_, _, _| {
            div().h(px(50.)).w_full().into_any()
        })
        .size_full()
        .pt(px(top))
        .pb(px(bottom))
    }
}

fn draw_list(cx: &mut VisualTestContext, state: &ListState, width: f32, padding: [f32; 2]) {
    cx.draw(point(px(0.), px(0.)), size(px(width), px(200.)), |_, cx| {
        cx.new(|_| Rows(state.clone(), padding)).into_any_element()
    });
}

#[gpui::test]
fn list_keeps_offscreen_height_estimates_on_resize(cx: &mut TestAppContext) {
    let cx = cx.add_empty_window();
    let state = ListState::new(20, ListAlignment::Top, px(0.));
    for item_ix in 0..20 {
        state.scroll_to(ListOffset {
            item_ix,
            offset_in_item: px(0.),
        });
        draw_list(cx, &state, 100., [0., 0.]);
    }
    state.scroll_to(ListOffset::default());
    draw_list(cx, &state, 100., [0., 0.]);
    assert_eq!(state.max_offset_for_scrollbar().y, px(800.));

    draw_list(cx, &state, 150., [0., 0.]);
    assert_eq!(state.max_offset_for_scrollbar().y, px(800.));
}

#[gpui::test]
fn list_scrollbar_reaches_the_padded_end(cx: &mut TestAppContext) {
    let cx = cx.add_empty_window();
    let state = ListState::new(10, ListAlignment::Top, px(0.)).measure_all();
    draw_list(cx, &state, 100., [20., 80.]);
    assert_eq!(state.max_offset_for_scrollbar().y, px(400.));

    state.scrollbar_drag_started();
    state.set_offset_from_scrollbar(point(px(0.), -state.max_offset_for_scrollbar().y));
    draw_list(cx, &state, 100., [20., 80.]);
    assert_eq!(state.scroll_px_offset_for_scrollbar().y, px(-400.));
    state.scrollbar_drag_ended();

    state.scroll_to_end();
    draw_list(cx, &state, 100., [20., 80.]);
    assert_eq!(state.scroll_px_offset_for_scrollbar().y, px(-400.));
}
