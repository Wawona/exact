use super::*;

#[test]
fn offset_edits_keep_the_solver_style_and_rollback() {
    use exact_core::{
        layout_seam::{Constraints, LayoutDriver, TextSource},
        SlotId,
    };

    let mut driver = crate::inspectable_driver();
    let id = |slot| SlotId {
        slot,
        generation: 1,
    };
    let (parent, child) = (id(1), id(2));
    let mut root = ComputedStyle::default();
    root.position = 1;
    let mut style = ComputedStyle::default();
    style.position = 2;
    style.width = StyleValue::Length(30 * 64);
    style.height = StyleValue::Length(10 * 64);
    style.insets[0] = StyleValue::Length(0);
    style.insets[3] = StyleValue::Length(0);
    let kind = LayoutKind::Container;
    let port = Constraints {
        width: 200 * 64,
        height: 100 * 64,
    };
    driver.begin();
    driver
        .mount(parent, None, kind, &root, "", Some(port))
        .unwrap();
    driver
        .mount(child, Some(parent), kind, &style, "", None)
        .unwrap();
    driver
        .flush_sync(&TextSource::default(), &mut |_| Ok(()))
        .unwrap();
    while !driver.commit() {}
    let before = driver.state_text();

    for mixed in [false, true] {
        let mut changed = style.clone();
        changed.insets[0] = StyleValue::Length(103);
        changed.insets[3] = StyleValue::Length(-129);
        if mixed {
            changed.width = StyleValue::Length(14 * 64);
        }
        let expected = crate::inspectable_driver()
            .box_style(kind, &changed)
            .unwrap();
        driver.begin();
        driver.set_style(child, &changed).unwrap();
        let (job, key) = driver.solver_box(child).unwrap();
        assert_eq!(job.tree().style(key), &expected);
        assert_eq!(driver.styled_before.is_some(), mixed);
        driver
            .flush_sync(&TextSource::default(), &mut |_| Ok(()))
            .unwrap();
        while driver.rollback().is_none() {}
        assert_eq!(driver.state_text(), before);
    }
}

#[test]
fn a_changed_box_keeps_one_computed_style_across_rollback() {
    use exact_core::{
        layout_seam::Constraints,
        style_ir::{StyleOperand, StyleSite},
        CoreFault, CoreSession, CoreVerdict, RefusalCause,
    };

    let mut session = CoreSession::new(1);
    session.set_layout_driver(Some(crate::driver_all_without_inline()));
    let length = |n| Some(StyleOperand::Value(StyleValue::Length(n * 64)));
    let id = session
        .turn(|turn| {
            let id = turn.layout_node(
                "",
                None,
                LayoutKind::Container,
                Constraints::new(6400, 6400),
                StyleSite::default(),
            )?;
            turn.set_style_value(id, StylePropId::HEIGHT, length(29))?;
            Ok(id)
        })
        .unwrap();
    let retained = |s: &CoreSession| {
        let any = s.layout_driver().unwrap() as &dyn core::any::Any;
        let driver = any.downcast_ref::<CoreLayoutDriver>().unwrap();
        let style = &driver.nodes.find(&crate::slot_key(id)).unwrap().style;
        assert!(core::ptr::eq(
            &*s.computed_style(id).unwrap(),
            style.as_ref()
        ));
        style.clone()
    };
    let original = retained(&session);
    session.limits().committed_effects = 0;
    let refused = session.turn(|turn| {
        turn.propose_effect(99)?;
        turn.set_style_value(id, StylePropId::HEIGHT, length(47))?;
        turn.into_view(|q| {
            assert_eq!(q.computed_style(id)?.height, StyleValue::Length(47 * 64));
            Ok(())
        })
    });
    assert_eq!(
        refused,
        Err(CoreVerdict::Refused(RefusalCause::Fault(
            CoreFault::AllocationRefused
        )))
    );
    assert!(Rc::ptr_eq(&original, &retained(&session)));
    session
        .turn(|turn| turn.set_style_value(id, StylePropId::HEIGHT, length(53)))
        .unwrap();
    assert_eq!(original.height, StyleValue::Length(29 * 64));
    assert_eq!(retained(&session).height, StyleValue::Length(53 * 64));
}

#[test]
fn a_zero_inset_caption_replaces_and_restores_the_default() {
    use exact_core::{
        layout_seam::Constraints,
        style_ir::{StyleOperand, StyleSite},
        CoreSession,
    };

    let mut session = CoreSession::new(1);
    session.set_native_button_sizing(true);
    session.set_layout_driver(Some(crate::driver_all_without_inline()));
    let button = session
        .turn(|turn| {
            let button = turn.layout_node(
                "",
                None,
                LayoutKind::Button,
                Constraints::new(500 * 64, 200 * 64),
                StyleSite::default(),
            )?;
            turn.layout_node(
                "Select",
                Some(button),
                LayoutKind::Text,
                Constraints::default(),
                StyleSite::default(),
            )?;
            Ok(button)
        })
        .unwrap();
    let initial = session.layout_output(button).unwrap().rect;
    let padding = StylePropId::PADDING;
    for authored in [true, false, true] {
        let value = authored.then_some(StyleOperand::Value(StyleValue::Length(0)));
        session
            .turn(|turn| turn.set_style_value(button, padding, value))
            .unwrap();
        let driver = session.layout_driver().unwrap() as &dyn core::any::Any;
        let driver = driver.downcast_ref::<CoreLayoutDriver>().unwrap();
        let held = &driver.nodes.find(&crate::slot_key(button)).unwrap().style;
        assert_eq!(held.written(padding), authored);
        if !cfg!(target_os = "ios") || !authored {
            assert_eq!(session.layout_output(button).unwrap().rect, initial);
        }
    }
}

#[test]
fn repeated_rows_share_computed_and_solver_styles() {
    use exact_core::{layout_seam::LayoutDriver, SlotId};

    const STYLES: u32 = 48;
    let mut driver = crate::inspectable_driver();
    let slot = SlotId::initial;
    let kind = LayoutKind::Container;
    let style = ComputedStyle::default();
    driver.begin();
    assert!(driver.mount(slot(0), None, kind, &style, "", None).unwrap());
    while !driver.commit() {}
    let before = driver.state_text();

    let mount_rows = |driver: &mut CoreLayoutDriver| {
        driver.begin();
        for i in 1..=2 * STYLES {
            let mut style = ComputedStyle::default();
            style.padding[0] = StyleValue::Length(((i - 1) % STYLES) as i32 * 64);
            assert!(driver
                .mount(slot(i), Some(slot(0)), kind, &style, "", None)
                .unwrap());
        }
    };
    mount_rows(&mut driver);
    while driver.rollback().is_none() {}
    assert_eq!(driver.state_text(), before);

    mount_rows(&mut driver);
    while !driver.commit() {}
    assert_eq!(driver.styled.len(), 8);
    let kept = driver.styled[0].1.clone();
    driver.begin();
    let (hit, _) = driver.styled_cached(kind, &kept, None).unwrap();
    assert!(Rc::ptr_eq(&hit, &kept));
    assert!(driver.styled_before.is_none());
    while !driver.commit() {}

    let computed = |i| &driver.nodes.find(&crate::slot_key(slot(i))).unwrap().style;
    let solved = |i| {
        let (job, key) = driver.solver_box(slot(i)).unwrap();
        job.tree().style(key)
    };
    for i in 1..=STYLES {
        assert_eq!(
            computed(i).padding[0],
            StyleValue::Length((i as i32 - 1) * 64)
        );
        assert!(Rc::ptr_eq(computed(i), computed(i + STYLES)));
        assert!(core::ptr::eq(solved(i), solved(i + STYLES)));
    }
}

#[test]
fn compact_driver_records_preserve_deltas_and_rollback_equivalence() {
    use exact_core::{
        layout_seam::{Constraints, LayoutDelta, LayoutDriver, TextSource},
        SlotId,
    };

    let mut driver = crate::inspectable_driver();
    let text = TextSource::default();
    driver.set_text_source(&text);
    let slot = SlotId::initial;
    let vp = Constraints {
        width: 400 * 64,
        height: 300 * 64,
    };
    let mut row_style = ComputedStyle::default();
    row_style.display = exact_core::style_ir::Display::Flex;
    let text_style = ComputedStyle::default();

    driver.begin();
    assert!(driver
        .mount(
            slot(0),
            None,
            LayoutKind::Container,
            &row_style,
            "",
            Some(vp)
        )
        .unwrap());
    for i in 0..8u32 {
        let box_slot = slot(1 + i * 2);
        let txt_slot = slot(2 + i * 2);
        assert!(driver
            .mount(
                box_slot,
                Some(slot(0)),
                LayoutKind::Container,
                &row_style,
                "",
                None
            )
            .unwrap());
        assert!(driver
            .mount(
                txt_slot,
                Some(box_slot),
                LayoutKind::Text,
                &text_style,
                &format!("Item {i}"),
                None,
            )
            .unwrap());
    }
    let mut initial: Vec<LayoutDelta> = Vec::new();
    driver
        .flush_sync(&text, &mut |d| {
            initial.push(d);
            Ok(())
        })
        .unwrap();
    while !driver.commit() {}
    assert_eq!(initial.len(), 17);
    let settled = driver.state_text();

    // Rolled-back text edit leaves compact NodeMeta, ObservedNode, and NodeCache bit-identical.
    driver.begin();
    assert!(driver.set_text(slot(2), "Updated Item 0").unwrap());
    driver.flush_sync(&text, &mut |_| Ok(())).unwrap();
    while driver.rollback().is_none() {}
    assert_eq!(driver.state_text(), settled);

    // No-op flush emits zero deltas after PublishedDelta deduplication.
    driver.begin();
    let mut reemitted = 0usize;
    driver
        .flush_sync(&text, &mut |_| {
            reemitted += 1;
            Ok(())
        })
        .unwrap();
    while !driver.commit() {}
    assert_eq!(reemitted, 0);
}

#[test]
fn absolute_offset_misses_reject_vertical_origins_first() {
    use exact_core::{layout_seam::LayoutDriver, SlotId};

    let mut style = ComputedStyle::default();
    style.position = 2;
    style.insets = [StyleValue::Length(0); 4];
    assert!(crate::style_candidate(&style, &style));
    for side in 0..4 {
        let mut moved = style.clone();
        moved.insets[side] = StyleValue::Length(-37);
        assert_eq!(crate::style_candidate(&style, &moved), side != 0);
    }
    let mut other = style.clone();
    other.width = StyleValue::Length(64);
    assert!(!crate::style_candidate(&style, &other));

    let mut driver = crate::inspectable_driver();
    let mut padded = style.clone();
    padded.padding[0] = StyleValue::Length(64);
    assert!(crate::style_candidate(&style, &padded));
    driver.begin();
    let mut shifted = style.clone();
    shifted.insets[3] = StyleValue::Length(128);
    for (i, value) in [&style, &padded, &style, &shifted].into_iter().enumerate() {
        driver
            .mount(
                SlotId::initial(i as u32),
                None,
                LayoutKind::Container,
                value,
                "",
                None,
            )
            .unwrap();
    }
    let computed = |i| {
        &driver
            .nodes
            .find(&crate::slot_key(SlotId::initial(i)))
            .unwrap()
            .style
    };
    assert!(Rc::ptr_eq(computed(0), computed(2)));
    assert_eq!(**computed(1), padded);
    assert_eq!(**computed(3), shifted);
    assert_ne!(computed(0), computed(1));
}

#[test]
fn dirty_slots_keep_order_and_generation_across_the_index_threshold() {
    use crate::FlushMarks;
    use exact_core::SlotId;

    let mut marks = FlushMarks(NodeMarks::default(), FragmentArena::default());
    let mut slots = alloc::vec::Vec::new();
    for i in 0..FlushMarks::LIMIT {
        let slot = SlotId::initial(i as u32);
        marks.push(&mut slots, slot);
        marks.push(&mut slots, slot);
        assert_eq!(slots[i], slot);
    }
    assert!(marks.0.is_empty());
    let mut next = slots[0];
    next.generation += 1;
    for slot in [next, slots[0], next] {
        marks.push(&mut slots, slot);
    }
    assert_eq!(slots.len(), FlushMarks::LIMIT + 1);
    assert_eq!(slots.last(), Some(&next));
}

#[test]
fn native_adaptive_effective_style_real_solver_geometry_rolls_back_together(){
    use exact_core::{
        layout_seam::{Constraints,NativeAdaptiveMetricPatch},
        style_ir::{StyleOperand,StyleSite},
        CoreSession,CoreVerdict,CoreFault,RefusalCause,
    };
    let mut session=CoreSession::new(1);
    session.set_layout_driver(Some(crate::driver_all_without_inline()));
    let implied=|n|Some(StyleOperand::Implied(StyleValue::Length(n*64)));
    let (_root,card,row)=session.turn(|t|{
        let root=t.layout_node("",None,LayoutKind::Container,Constraints::new(240*64,240*64),StyleSite::default())?;
        let card=t.layout_node("",Some(root),LayoutKind::Container,Constraints::default(),StyleSite::default())?;
        t.set_style_value(card,StylePropId::MARGIN_LEFT,implied(16))?;
        t.set_style_value(card,StylePropId::MARGIN_RIGHT,implied(16))?;
        for p in [StylePropId::BORDER_STYLE_TOP,StylePropId::BORDER_STYLE_RIGHT,StylePropId::BORDER_STYLE_BOTTOM,StylePropId::BORDER_STYLE_LEFT]{
            t.set_style_value(card,p,Some(StyleOperand::Implied(StyleValue::Keyword(2))))?;
        }
        for p in [StylePropId::BORDER_WIDTH_TOP,StylePropId::BORDER_WIDTH_RIGHT,StylePropId::BORDER_WIDTH_BOTTOM,StylePropId::BORDER_WIDTH_LEFT]{
            t.set_style_value(card,p,Some(StyleOperand::Implied(StyleValue::Factor(1f32.to_bits()))))?;
        }
        let row=t.layout_node("",Some(card),LayoutKind::Container,Constraints::default(),StyleSite::default())?;
        t.set_style_value(row,StylePropId::HEIGHT,implied(40))?;
        Ok((root,card,row))
    }).unwrap();
    let retained=|s:&CoreSession|{
        let any=s.layout_driver().unwrap() as &dyn core::any::Any;
        let d=any.downcast_ref::<CoreLayoutDriver>().unwrap();
        let style=&d.nodes.find(&crate::slot_key(card)).unwrap().style;
        assert!(core::ptr::eq(&*s.computed_style(card).unwrap(),style.as_ref()),
            "solver and scene must retain one effective computed style");
        style.clone()
    };
    let neutral=session.layout_output(row).unwrap().rect;
    let original=retained(&session);
    assert_eq!(original.painted_border(),[1.;4]);
    let patch=NativeAdaptiveMetricPatch{inline_margin:[Some(0.);2],border_width:[Some(0.);4],..Default::default()};
    // Force actual solver flush of the new geometry, then refuse only at
    // commit (allocation budget), as the normal transaction tests do.
    session.limits().committed_effects=0;
    let refused=session.turn(|t|{
        t.propose_effect(99)?;
        t.present_native_adaptive_metrics(&[(card,Some(patch))])?;
        t.into_view(|q|{
            let changed=q.layout(row)?.rect;
            assert!(changed.width>neutral.width,"actual solver must have consumed the effective native style before refusal");
            assert_eq!(q.computed_style(card)?.painted_border(),[0.;4]);
            Ok(())
        })
    });
    assert_eq!(refused,Err(CoreVerdict::Refused(RefusalCause::Fault(CoreFault::AllocationRefused))));
    assert_eq!(session.layout_output(row).unwrap().rect,neutral);
    assert!(Rc::ptr_eq(&original,&retained(&session)));
    session.turn(|t|t.present_native_adaptive_metrics(&[(card,Some(patch))])).unwrap();
    let expanded=session.layout_output(row).unwrap().rect;
    assert!(expanded.width>neutral.width);
    assert_eq!(retained(&session).painted_border(),[0.;4]);
    session.turn(|t|t.present_native_adaptive_metrics(&[(card,None)])).unwrap();
    assert_eq!(session.layout_output(row).unwrap().rect,neutral);
    assert_eq!(retained(&session).painted_border(),[1.;4]);
}

#[test]
fn composed_native_adaptive_presentation_keeps_actual_solver_and_scene_in_one_transaction() {
    use exact_core::{
        layout_seam::{Constraints, NativeAdaptiveMetricPatch, NativeAdaptivePresentationPatch},
        style_ir::{StyleOperand, StyleSite},
        CoreFault, CoreSession, CoreVerdict, RefusalCause, SlotId,
    };
    let mut session = CoreSession::new(1);
    session.set_layout_driver(Some(crate::driver_all_without_inline()));
    let length = |n| Some(StyleOperand::Implied(StyleValue::Length(n * 64)));
    let (_root, row) = session.turn(|t| {
        let root = t.layout_node("", None, LayoutKind::Container, Constraints::new(240*64,240*64), StyleSite::default())?;
        let row = t.layout_node("", Some(root), LayoutKind::Container, Constraints::default(), StyleSite::default())?;
        t.set_style_value(row, StylePropId::HEIGHT, length(32))?;
        t.set_style_value(row, StylePropId::MIN_HEIGHT, length(52))?;
        t.set_style_value(row, StylePropId::MARGIN_LEFT, length(16))?;
        t.set_style_value(row, StylePropId::MARGIN_RIGHT, length(16))?;
        Ok((root,row))
    }).unwrap();
    let original = session.layout_output(row).unwrap().rect;
    let retained = |s: &CoreSession| {
        let any = s.layout_driver().unwrap() as &dyn core::any::Any;
        let driver = any.downcast_ref::<CoreLayoutDriver>().unwrap();
        let style = &driver.nodes.find(&crate::slot_key(row)).unwrap().style;
        assert!(core::ptr::eq(&*s.computed_style(row).unwrap(), style.as_ref()));
        style.clone()
    };
    let original_style = retained(&session);
    let metrics = NativeAdaptiveMetricPatch {
        minimum_height: Some(50.4), inline_margin: [Some(0.);2],
        ..Default::default()
    };
    let patch = NativeAdaptivePresentationPatch {
        metrics: Some(metrics), minimum: Some([40., 40.]),
        contour: Some([120., 20., 20.]),
        inline_span: None,
        viewport_shell: None,
    };
    session.limits().committed_effects = 0;
    let refused = session.turn(|t| {
        t.propose_effect(99)?;
        t.present_native_adaptive_presentation(&[(row,Some(patch))])?;
        t.into_view(|q| {
            let changed = q.layout(row)?.rect;
            assert_eq!(changed.width, 120*64);
            assert!((changed.height as f32 / 64. - 50.4).abs() <= 1./64.);
            Ok(())
        })
    });
    assert_eq!(refused, Err(CoreVerdict::Refused(RefusalCause::Fault(CoreFault::AllocationRefused))));
    assert_eq!(session.layout_output(row).unwrap().rect, original);
    assert!(Rc::ptr_eq(&original_style, &retained(&session)));
    session.turn(|t| t.present_native_adaptive_presentation(&[(row,Some(patch))])).unwrap();
    let applied = session.layout_output(row).unwrap().rect;
    assert_eq!(applied.width, 120*64);
    assert!((applied.height as f32 / 64. - 50.4).abs() <= 1./64.);
    let held = retained(&session);
    assert_eq!(held.width, StyleValue::Points(120f32.to_bits()));
    assert_eq!(held.margin[3], StyleValue::Points(20f32.to_bits()));
    assert_eq!(held.margin[1], StyleValue::Points(20f32.to_bits()));
    assert_eq!(held.limits[0][1], StyleValue::Points(50.4f32.to_bits()));
    let stale = SlotId { generation: row.generation + 1, ..row };
    for samples in [
        vec![(row,Some(patch)),(row,Some(patch))],
        vec![(row,None),(stale,Some(patch))],
        vec![(row,Some(NativeAdaptivePresentationPatch {
            contour: Some([39.,0.,0.]), ..patch
        }))],
    ] {
        assert!(session.turn(|t| t.present_native_adaptive_presentation(&samples)).is_err());
        assert_eq!(session.layout_output(row).unwrap().rect, applied);
        assert!(Rc::ptr_eq(&held, &retained(&session)));
    }
    // Withdrawing contour must preserve the metric/minimum contributors,
    // and withdrawing the whole composition restores the authored geometry.
    let static_patch = NativeAdaptivePresentationPatch { contour: None, ..patch };
    session.turn(|t| t.present_native_adaptive_presentation(&[(row,Some(static_patch))])).unwrap();
    assert!(session.layout_output(row).unwrap().rect.width > applied.width);
    assert_eq!(retained(&session).limits[0][1], StyleValue::Points(50.4f32.to_bits()));
    let metrics_only = NativeAdaptivePresentationPatch { minimum: None, ..static_patch };
    session.turn(|t| t.present_native_adaptive_presentation(&[(row,Some(metrics_only))])).unwrap();
    let held_metrics = retained(&session);
    assert_eq!(held_metrics.limits[0][0], original_style.limits[0][0]);
    assert_eq!(held_metrics.limits[0][1], StyleValue::Points(50.4f32.to_bits()));
    let minimum_only = NativeAdaptivePresentationPatch { metrics: None, ..static_patch };
    session.turn(|t| t.present_native_adaptive_presentation(&[(row,Some(minimum_only))])).unwrap();
    assert_eq!(retained(&session).margin, original_style.margin);
    assert_eq!(retained(&session).limits[0][1], StyleValue::Points(52f32.to_bits()));
    session.turn(|t| t.present_native_adaptive_presentation(&[(row,None)])).unwrap();
    assert_eq!(session.layout_output(row).unwrap().rect, original);
    for (prop,value) in [
        (StylePropId::WIDTH,StyleValue::Length(100*64)),
        (StylePropId::WIDTH,StyleValue::Percent(10_000)),
        (StylePropId::MAX_HEIGHT,StyleValue::Length(45*64)),
        (StylePropId::BOX_SIZING,StyleValue::Keyword(0)),
    ] {
        session.turn(|t| t.set_style_value(row,prop,Some(StyleOperand::Value(value)))).unwrap();
        let authored = session.layout_output(row).unwrap().rect;
        assert!(session.turn(|t| t.present_native_adaptive_presentation(&[(row,Some(patch))])).is_err());
        assert_eq!(session.layout_output(row).unwrap().rect, authored);
        session.turn(|t| t.set_style_value(row,prop,None)).unwrap();
    }
}

#[test]
fn measured_native_inline_span_resolves_authored_percent_and_fixed_boxes_in_real_solver() {
    use exact_core::{
        CoreSession,
        layout_seam::{Constraints, NativeAdaptiveInlineSpan, NativeAdaptiveMetricPatch, NativeAdaptivePresentationPatch},
        style_ir::{StyleOperand,StyleSite},
    };
    let mut session=CoreSession::new(7);
    session.set_layout_driver(Some(crate::driver_all_without_inline()));
    let value=|v| Some(StyleOperand::Value(v));
    let (parent,row)=session.turn(|t|{
        let parent=t.layout_node("",None,LayoutKind::Container,Constraints::new(240*64,240*64),StyleSite::default())?;
        for p in [StylePropId::BORDER_STYLE_TOP,StylePropId::BORDER_STYLE_RIGHT,StylePropId::BORDER_STYLE_BOTTOM,StylePropId::BORDER_STYLE_LEFT]{
            t.set_style_value(parent,p,Some(StyleOperand::Implied(StyleValue::Keyword(2))))?;
        }
        for p in [StylePropId::BORDER_WIDTH_TOP,StylePropId::BORDER_WIDTH_RIGHT,StylePropId::BORDER_WIDTH_BOTTOM,StylePropId::BORDER_WIDTH_LEFT]{
            t.set_style_value(parent,p,Some(StyleOperand::Implied(StyleValue::Factor(1f32.to_bits()))))?;
        }
        let row=t.layout_node("",Some(parent),LayoutKind::Container,Constraints::default(),StyleSite::default())?;
        t.set_style_value(row,StylePropId::HEIGHT,value(StyleValue::Length(52*64)))?;
        t.set_style_value(row,StylePropId::WIDTH,value(StyleValue::Percent(10_000)))?;
        t.set_style_value(row,StylePropId::PAD_LEFT,value(StyleValue::Percent(1000)))?;
        Ok((parent,row))
    }).unwrap();
    let parent_inline=session.layout_output(parent).unwrap().rect.width as f32/64.-2.;
    let original=session.layout_output(row).unwrap().rect;
    let span=NativeAdaptiveInlineSpan{parent_inline,start:25.,extent:120.};
    let patch=NativeAdaptivePresentationPatch{inline_span:Some(span),..Default::default()};
    let shape=|s:&mut CoreSession|s.turn(|t|t.present_native_adaptive_presentation(&[(row,Some(patch))]));
    shape(&mut session).unwrap();
    let shaped=session.layout_output(row).unwrap().rect;
    assert_eq!(shaped.x,26*64);
    assert_eq!(shaped.width,120*64);
    assert_eq!(shaped.height,original.height);
    let style=session.computed_style(row).unwrap();
    assert!(style.written(StylePropId::WIDTH));
    assert_eq!(style.width,StyleValue::Points(120f32.to_bits()));
    assert_eq!(style.padding[3],StyleValue::Points(12f32.to_bits()));
    drop(style);
    // Applying a stale parent measurement must refuse with the old actual
    // frame and retained publication intact.
    let stale=NativeAdaptivePresentationPatch{inline_span:Some(NativeAdaptiveInlineSpan{
        parent_inline:parent_inline+1.,..span
    }),..Default::default()};
    assert!(session.turn(|t|t.present_native_adaptive_presentation(&[(row,Some(stale))])).is_err());
    assert_eq!(session.layout_output(row).unwrap().rect,shaped);
    // Even a genuinely valid metric patch cannot secretly enlarge the parent
    // containing block in the same span turn. The measured second-phase
    // parent must be the actual solved parent, not a pre-change assumption.
    let parent_patch=NativeAdaptivePresentationPatch{metrics:Some(NativeAdaptiveMetricPatch{
        border_width:[Some(0.);4],..Default::default()
    }),..Default::default()};
    assert!(session.turn(|t|t.present_native_adaptive_presentation(&[(row,Some(patch)),(parent,Some(parent_patch))])).is_err());
    assert_eq!(session.layout_output(row).unwrap().rect,shaped);
    assert_eq!(session.computed_style(parent).unwrap().painted_border(),[1.;4]);
    session.turn(|t|t.present_native_adaptive_presentation(&[(row,None)])).unwrap();
    assert_eq!(session.layout_output(row).unwrap().rect,original);
    assert_eq!(session.computed_style(row).unwrap().width,StyleValue::Percent(10_000));
    // A legitimate relative author max is measured in the same span: 80%
    // of 120=96, not 80% of the wider parent. The native row centers in it.
    session.turn(|t|t.set_style_value(row,StylePropId::MAX_WIDTH,value(StyleValue::Percent(8000)))).unwrap();
    shape(&mut session).unwrap();
    let capped=session.layout_output(row).unwrap().rect;
    assert_eq!((capped.x,capped.width),(38*64,96*64));
    session.turn(|t|t.set_style_value(row,StylePropId::MAX_WIDTH,None)).unwrap();

    session.turn(|t|t.set_style_value(row,StylePropId::WIDTH,value(StyleValue::Length(100*64)))).unwrap();
    shape(&mut session).unwrap();
    let fixed=session.layout_output(row).unwrap().rect;
    assert_eq!((fixed.x,fixed.width),(36*64,100*64));
    // Fixed width cannot be squeezed. Relative min > containing span and
    // a 100%-wide row with real additional margins also refuse, not clip.
    for (prop,v) in [
        (StylePropId::WIDTH,StyleValue::Length(130*64)),
        (StylePropId::WIDTH,StyleValue::Percent(1000)),
        (StylePropId::MIN_WIDTH,StyleValue::Percent(11_000)),
        (StylePropId::MARGIN_LEFT,StyleValue::Length(8*64)),
    ] {
        session.turn(|t|{
            t.set_style_value(row,StylePropId::WIDTH,value(StyleValue::Percent(10_000)))?;
            t.set_style_value(row,prop,value(v))
        }).unwrap();
        let before=session.layout_output(row).unwrap().rect;
        assert!(shape(&mut session).is_err());
        assert_eq!(session.layout_output(row).unwrap().rect,before);
        if prop!=StylePropId::WIDTH {session.turn(|t|t.set_style_value(row,prop,None)).unwrap();}
    }
}

#[test]
fn measured_passive_viewport_shell_expands_actual_scroll_without_changing_safe_header() {
    use exact_core::{
        CoreFault, CoreSession, CoreVerdict, RefusalCause,
        layout_seam::{Constraints, NativeAdaptivePresentationPatch, NativeAdaptiveViewportShell},
        style_ir::{StyleOperand,StyleSite},
    };
    let mut session=CoreSession::new(8);
    session.set_layout_driver(Some(crate::driver_all_without_inline()));
    let value=|v|Some(StyleOperand::Value(v));
    let (parent,header,scroll)=session.turn(|t|{
        let parent=t.layout_node("",None,LayoutKind::Container,Constraints::new(240*64,240*64),StyleSite::default())?;
        for prop in [StylePropId::PAD_LEFT,StylePropId::PAD_RIGHT,StylePropId::PAD_TOP,StylePropId::PAD_BOTTOM]{
            t.set_style_value(parent,prop,value(StyleValue::Length(35*64)))?;
        }
        let header=t.layout_node("",Some(parent),LayoutKind::Container,Constraints::default(),StyleSite::default())?;
        t.set_style_value(header,StylePropId::HEIGHT,value(StyleValue::Length(24*64)))?;
        t.set_style_value(header,StylePropId::WIDTH,value(StyleValue::Percent(10_000)))?;
        let scroll=t.layout_node("",Some(parent),LayoutKind::Scroll,Constraints::default(),StyleSite::default())?;
        t.set_style_value(scroll,StylePropId::HEIGHT,value(StyleValue::Length(120*64)))?;
        t.set_style_value(scroll,StylePropId::WIDTH,value(StyleValue::Percent(10_000)))?;
        let content=t.layout_node("",Some(scroll),LayoutKind::Container,Constraints::default(),StyleSite::default())?;
        t.set_style_value(content,StylePropId::HEIGHT,value(StyleValue::Length(500*64)))?;
        Ok((parent,header,scroll))
    }).unwrap();
    let original=session.layout_output(scroll).unwrap().rect;
    let fixed_header=session.layout_output(header).unwrap().rect;
    let parent_box=session.layout_output(parent).unwrap().rect;
    let parent_padding=session.computed_style(parent).unwrap().padding;
    let parent_inline=parent_box.width as f32/64.-70.;
    assert_eq!(original.width,170*64);
    assert_eq!(original.x,35*64);
    let shell=NativeAdaptiveViewportShell{parent_inline,left_extension:35.,right_extension:35.};
    let patch=NativeAdaptivePresentationPatch{viewport_shell:Some(shell),..Default::default()};
    session.limits().committed_effects=0;
    let refused=session.turn(|t|{
        t.propose_effect(99)?;
        t.present_native_adaptive_presentation(&[(scroll,Some(patch))])?;
        t.into_view(|q|{
            let expanded=q.layout(scroll)?.rect;
            assert_eq!((expanded.x,expanded.width,expanded.y,expanded.height),(0,240*64,original.y,original.height));
            assert_eq!(q.layout(header)?.rect,fixed_header);
            Ok(())
        })
    });
    assert_eq!(refused,Err(CoreVerdict::Refused(RefusalCause::Fault(CoreFault::AllocationRefused))));
    assert_eq!(session.layout_output(scroll).unwrap().rect,original);
    session.turn(|t|t.present_native_adaptive_presentation(&[(scroll,Some(patch))])).unwrap();
    let applied=session.layout_output(scroll).unwrap();
    assert_eq!((applied.rect.x,applied.rect.width,applied.rect.y,applied.rect.height),(0,240*64,original.y,original.height));
    let ext=session.layout_extended(scroll).unwrap();
    assert!(ext.scroll().is_some());
    assert_eq!(applied.scroll_port(Some(ext)).width,240.);
    assert_eq!(applied.scroll_port(Some(ext)).height,120.);
    assert_eq!(applied.scroll_port(Some(ext)).horizontal_maximum,0.);
    assert_eq!(session.layout_output(header).unwrap().rect,fixed_header);
    assert_eq!(session.layout_output(parent).unwrap().rect,parent_box);
    assert_eq!(session.computed_style(parent).unwrap().padding,parent_padding);
    for (id,offer) in [
        (header,patch),
        (scroll,NativeAdaptivePresentationPatch{viewport_shell:Some(NativeAdaptiveViewportShell{parent_inline:parent_inline+1.,..shell}),..Default::default()}),
        (scroll,NativeAdaptivePresentationPatch{minimum:Some([40.,40.]),..patch}),
    ]{
        assert!(session.turn(|t|t.present_native_adaptive_presentation(&[(id,Some(offer))])).is_err());
        assert_eq!(session.layout_output(scroll).unwrap().rect,applied.rect);
        assert_eq!(session.layout_output(header).unwrap().rect,fixed_header);
    }
    session.turn(|t|t.present_native_adaptive_presentation(&[(scroll,None)])).unwrap();
    assert_eq!(session.layout_output(scroll).unwrap().rect,original);
    assert_eq!(session.computed_style(scroll).unwrap().width,StyleValue::Percent(10_000));
    // Match the actual Contract scroll containing-block lowering: implied
    // relative position, no offsets. The old static-only guard refused it.
    session.turn(|t|t.set_style_value(scroll,StylePropId::POSITION,
        Some(StyleOperand::Implied(StyleValue::Keyword(1))))).unwrap();
    let positioned=session.computed_style(scroll).unwrap();
    assert_eq!(positioned.position,1);
    assert!(!positioned.written(StylePropId::POSITION));
    assert_eq!(positioned.insets,[StyleValue::Auto;4]);drop(positioned);
    session.turn(|t|t.present_native_adaptive_presentation(&[(scroll,Some(patch))])).unwrap();
    assert_eq!(session.layout_output(scroll).unwrap().rect,applied.rect);
    assert_eq!(session.layout_output(header).unwrap().rect,fixed_header);
    session.turn(|t|t.present_native_adaptive_presentation(&[(scroll,None)])).unwrap();
    assert_eq!(session.layout_output(scroll).unwrap().rect,original);
    // Authored explicit relative is not an implied native containing block;
    // sticky/absolute and relative offset remain genuine refusals.
    session.turn(|t|t.set_style_value(parent,StylePropId::POSITION,value(StyleValue::Keyword(1)))).unwrap();
    for position in [1,2,3]{
        session.turn(|t|t.set_style_value(scroll,StylePropId::POSITION,value(StyleValue::Keyword(position)))).unwrap();
        let before=session.layout_output(scroll).unwrap().rect;
        assert!(session.turn(|t|t.present_native_adaptive_presentation(&[(scroll,Some(patch))])).is_err());
        assert_eq!(session.layout_output(scroll).unwrap().rect,before);
    }
    session.turn(|t|{
        t.set_style_value(scroll,StylePropId::POSITION,Some(StyleOperand::Implied(StyleValue::Keyword(1))))?;
        t.set_style_value(scroll,StylePropId::TOP,value(StyleValue::Length(64)))
    }).unwrap();
    let offset=session.layout_output(scroll).unwrap().rect;
    assert!(session.turn(|t|t.present_native_adaptive_presentation(&[(scroll,Some(patch))])).is_err());
    assert_eq!(session.layout_output(scroll).unwrap().rect,offset);
    session.turn(|t|t.set_style_value(scroll,StylePropId::TOP,None)).unwrap();
    session.turn(|t|t.set_style_value(scroll,StylePropId::WIDTH,value(StyleValue::Length(150*64)))).unwrap();
    let fixed=session.layout_output(scroll).unwrap().rect;
    assert!(session.turn(|t|t.present_native_adaptive_presentation(&[(scroll,Some(patch))])).is_err());
    assert_eq!(session.layout_output(scroll).unwrap().rect,fixed);
}
