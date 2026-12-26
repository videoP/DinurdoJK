//! Studio widgets are shared. Integration tests also exercise app-owned controls.
pub(super) use jka_menu::render_studio_ui::*;

#[cfg(test)]
mod tests {
    #[test]
    fn background_picker_keeps_panel_open_for_choices_and_map() {
        use egui::{Context,Event,Modifiers,PointerButton,RawInput,Rect,pos2,vec2};
        use crate::app::render_studio::StudioBackground;
        struct State {open:bool,background:StudioBackground,map:u8,button:Rect,combo:Rect,
            choices:[Rect;5],items:[Rect;2],frame:u64,jitter:bool}
        fn frame(ctx:&Context,state:&mut State,events:Vec<Event>) {
            state.frame+=1;
            let _=ctx.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(pos2(0.0,0.0),vec2(640.0,480.0))),events,..Default::default()},|ui|{
                egui::CentralPanel::default().show(ui,|ui|{
                    // Exercise the custom toolbar and changing widget counts,
                    // which the original plain-button regression did not cover.
                    if state.jitter {for _ in 0..state.frame%2 {ui.allocate_space(vec2(1.0,1.0));}}
                    super::region(ui,Rect::from_min_max(pos2(300.0,30.0),pos2(630.0,60.0)),
                        "studio_viewer_profile",egui::Layout::left_to_right(egui::Align::Center),|ui|{
                        let button=super::settings_button(ui,"studio_background_button","Background",true);
                        state.button=button.rect;
                        let mut open=state.open;
                        super::settings_popup(&button,&mut open,|ui|{
                            super::editor_style(ui);ui.set_width(280.0);
                            state.choices=super::super::render_studio::studio_background_choices(ui,&mut state.background).map(|r|r.rect);
                            if state.background==StudioBackground::Levelshot || state.background==StudioBackground::Bsp {
                                super::prop_row(ui,"Map",|ui|{
                                    let combo=super::combo_box("studio_background_map_inspector").width(ui.available_width())
                                        .selected_text(if state.map==0 {"mp/ffa3"}else{"mp/ffa4"})
                                        .show_ui(ui,|ui|{
                                            state.items[0]=ui.selectable_value(&mut state.map,0,"mp/ffa3").rect;
                                            state.items[1]=ui.selectable_value(&mut state.map,1,"mp/ffa4").rect;
                                        });
                                    state.combo=combo.response.rect;
                                });
                            }
                            super::hint(ui,"Demo clips show their recorded world. This background applies to character footage.");
                        });
                        state.open=open;
                    });
                    let viewport=Rect::from_min_max(pos2(20.0,64.0),pos2(630.0,400.0));
                    let response=ui.interact(viewport,ui.make_persistent_id("studio_stage_navigation"),egui::Sense::click_and_drag());
                    if response.contains_pointer() && ui.ctx().input(|i|i.pointer.any_pressed()){response.request_focus();}
                });
            });
        }
        fn click(ctx:&Context,state:&mut State,pos:egui::Pos2) {
            frame(ctx,state,vec![Event::PointerMoved(pos)]);
            for pressed in [true,false] {frame(ctx,state,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
            frame(ctx,state,vec![]);
        }
        for jitter in [false,true] {
            let ctx=Context::default();
            let mut state=State{open:false,background:StudioBackground::Black,map:0,button:Rect::NOTHING,
                combo:Rect::NOTHING,choices:[Rect::NOTHING;5],items:[Rect::NOTHING;2],frame:0,jitter};
            frame(&ctx,&mut state,vec![]);
            let center=state.button.center();click(&ctx,&mut state,center);
            assert!(state.open,"jitter={jitter}: open Background");
            let center=state.choices[2].center();click(&ctx,&mut state,center);
            assert!(state.background==StudioBackground::Blue,"jitter={jitter}: choose Blue screen");
            assert!(state.open,"jitter={jitter}: choosing Blue must keep Background open");
            let center=state.choices[1].center();
            frame(&ctx,&mut state,vec![Event::PointerMoved(center),
                Event::PointerButton{pos:center,button:PointerButton::Primary,pressed:true,modifiers:Modifiers::NONE},
                Event::PointerButton{pos:center,button:PointerButton::Primary,pressed:false,modifiers:Modifiers::NONE}]);
            frame(&ctx,&mut state,vec![]);
            assert!(state.background==StudioBackground::Green,"jitter={jitter}: fast click must choose Green");
            assert!(state.open);
            let center=state.choices[3].center();click(&ctx,&mut state,center);
            let center=state.combo.center();click(&ctx,&mut state,center);
            assert!(state.open && egui::Popup::is_any_open(&ctx),"jitter={jitter}: Map dropdown must stay open");
            let center=state.items[1].center();click(&ctx,&mut state,center);
            assert_eq!(state.map,1);assert!(state.open);
            click(&ctx,&mut state,pos2(100.0,440.0));
            assert!(!state.open,"jitter={jitter}: outside click must dismiss settings");
        }
    }
    #[test]
    fn timecode_counts_frames_at_project_rate() {
        assert_eq!(super::timecode(0.0, 30), "00:00:00:00");
        assert_eq!(super::timecode(1.5, 30), "00:00:01:15");
        assert_eq!(super::timecode(3725.0 + 23.0 / 24.0, 24), "01:02:05:23");
    }
}
