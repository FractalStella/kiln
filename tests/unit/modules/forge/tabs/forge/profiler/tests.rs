use super::*;

#[test]
fn late_pipeline_compiles_are_recorded_as_stalls_and_loading_ones_are_not() {
    let mut prof: Prof = Prof::default();
    let sample = |pipes: [f32; 5], ms: f32| Sample { pipes, process_ms: ms, ..Default::default() };
    prof.push(sample([1.0, 4.0, 2.0, 0.0, 0.0], 5.0));
    prof.push(sample([2.0, 9.0, 4.0, 1.0, 0.0], 30.0));
    assert_eq!(prof.samples.back().unwrap().pipes_new, 9.0);
    assert!(prof.stalls.is_empty(), "compiles right after the start are loading work");
    prof.started = Some(Instant::now() - Duration::from_secs(10));
    prof.push(sample([2.0, 12.0, 4.0, 1.0, 0.0], 41.0));
    prof.push(sample([2.0, 12.0, 4.0, 1.0, 0.0], 4.0));
    assert_eq!(prof.stalls.len(), 1);
    let stall: &Stall = &prof.stalls[0];
    assert_eq!(stall.new, [0.0, 3.0, 0.0, 0.0, 0.0]);
    assert!(stall.describe().contains("3 new pipelines (mesh 3)") && stall.describe().contains("41 ms"), "{}", stall.describe());
}

#[test]
fn pipeline_counters_come_from_the_host_reply() {
    let s: Sample = sample_from(&json!({"pipes": [1, 2, 3, 4, 5]}));
    assert_eq!(s.pipes, [1.0, 2.0, 3.0, 4.0, 5.0]);
    assert_eq!(sample_from(&json!({})).pipes, [0.0; 5]);
}

#[test]
fn samples_come_from_the_host_reply() {
    let reply: Value = json!({"fps": 59, "time_process": 1.5, "time_physics": 0.5, "draw": 120, "objects": 80, "nodes": 300, "mem": 104857600, "vram": 52428800, "orphans": 2});
    let sample: Sample = sample_from(&reply);
    assert_eq!((sample.fps, sample.draws, sample.nodes, sample.orphans), (59.0, 120.0, 300.0, 2.0));
    assert!((sample.memory_mb - 100.0).abs() < 1e-3 && (sample.video_mb - 50.0).abs() < 1e-3);
    assert_eq!(sample_from(&Value::Null), Sample::default());
}

#[test]
fn the_history_is_bounded() {
    let mut prof: Prof = Prof::default();
    for index in 0..(HISTORY + 50) {
        prof.push(Sample { fps: index as f32, ..Default::default() });
    }
    assert_eq!(prof.samples.len(), HISTORY);
    assert_eq!(prof.samples.front().unwrap().fps, 50.0);
    prof.paused = true;
    prof.push(Sample::default());
    assert_eq!(prof.samples.len(), HISTORY);
    assert_eq!(prof.series(|s| s.fps).len(), HISTORY);
}

#[test]
fn monitors_report_min_average_max_and_hover_values() {
    assert_eq!(stats(&[]), (0.0, 0.0, 0.0));
    assert_eq!(stats(&[2.0, 4.0, 6.0]), (2.0, 4.0, 6.0));
    assert_eq!(value_at(&[1.0, 2.0, 3.0], 0.0), Some(1.0));
    assert_eq!(value_at(&[1.0, 2.0, 3.0], 1.0), Some(3.0));
    assert_eq!(value_at(&[], 0.5), None);
    let mut prof: Prof = Prof::default();
    for index in 0..10 {
        prof.push(Sample { fps: 60.0 - index as f32, draws: 100.0 + index as f32, objects: 5.0, memory_mb: 200.0, ..Default::default() });
    }
    assert_eq!(stats(&prof.series(|s| s.fps)).2, 60.0);
    assert_eq!(stats(&prof.series(|s| s.draws)).0, 100.0);
    assert_eq!(stats(&prof.series(|s| s.memory_mb)).1, 200.0);
}

#[test]
fn chart_tops_are_round_numbers() {
    assert_eq!(nice_top(&[0.3, 0.7]), 1.0);
    assert_eq!(nice_top(&[13.0]), 20.0);
    assert_eq!(nice_top(&[320.0]), 500.0);
    assert_eq!(nice_top(&[]), 0.001);
}

#[test]
fn scene_cost_counts_the_expensive_things() {
    let text = "[gd_scene format=3]\n[ext_resource type=\"Texture2D\" path=\"res://a.png\" id=\"1\"]\n[node name=\"R\" type=\"Node3D\"]\n[node name=\"Sun\" type=\"DirectionalLight3D\" parent=\".\"]\nshadow_enabled = true\n[node name=\"M\" type=\"MeshInstance3D\" parent=\".\"]\n[node name=\"P\" type=\"GPUParticles3D\" parent=\".\"]\namount = 300\n";
    let c = scene_cost(text);
    assert_eq!((c.nodes, c.meshes, c.lights, c.shadow_lights, c.particles, c.textures), (4, 1, 1, 1, 300, 1));
    assert!(c.score > 50);
}
