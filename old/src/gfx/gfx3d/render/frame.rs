//! One picture: everything brought up to date, then drawn.
use super::*;

pub(super) struct Target {
    pub w: u32,
    pub h: u32,
    pub msaa: u32,
    pub msaa_view: Option<wgpu::TextureView>,
    pub resolve: wgpu::Texture,
    pub resolve_view: wgpu::TextureView,
    pub depth_view: wgpu::TextureView,
}
pub(super) struct Post {
    pub fx: crate::screenfx::render::FxRenderer,
    pub _tex: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub w: u32,
    pub h: u32,
    pub bg: wgpu::BindGroup,
}
#[derive(Default)]
struct FogWalls {
    n: usize,
    inv: [[f32; 16]; 8],
    col: [[f32; 4]; 8],
    emi: [[f32; 4]; 8],
    ext: [[f32; 4]; 8],
}

impl Renderer {
    pub(super) fn ensure_target(&mut self, w: u32, h: u32, msaa: u32, filter: wgpu::FilterMode) {
        if self.target.as_ref().is_some_and(|t| t.w == w && t.h == h && t.msaa == msaa) && self.tex_filter == filter {
            return;
        }
        let d = &self.g.device;
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let tex = |fmt, samples, usage| {
            d.create_texture(&wgpu::TextureDescriptor {
                label: Some("viewport"),
                size,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format: fmt,
                usage,
                view_formats: &[],
            })
        };
        let resolve = tex(
            COLOR_FMT,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );
        let resolve_view = resolve.create_view(&Default::default());
        let msaa_view = if msaa > 1 {
            Some(tex(COLOR_FMT, msaa, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default()))
        } else {
            None
        };
        let depth_view = tex(DEPTH_FMT, msaa, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        let mut r = self.rs.renderer.write();
        match self.tex_id {
            Some(id) => r.update_egui_texture_from_wgpu_texture(d, &resolve_view, filter, id),
            None => self.tex_id = Some(r.register_native_texture(d, &resolve_view, filter)),
        }
        drop(r);
        self.tex_filter = filter;
        self.target = Some(Target { w, h, msaa, msaa_view, resolve, resolve_view, depth_view });
    }

    pub fn render(&mut self, fp: &Frame) -> Option<egui::TextureId> {
        let scene = fp.scene;
        let view = fp.view;
        let (pw, ph) = fp.px;
        if pw < 4 || ph < 4 {
            return self.tex_id;
        }
        let (tw, th) = if view.psx {
            let s = (view.psx_res as f32 / pw as f32).min(1.0);
            (((pw as f32 * s) as u32).max(8), ((ph as f32 * s) as u32).max(8))
        } else {
            (pw, ph)
        };
        let msaa = if view.psx { 1 } else { 4 };
        self.ensure_target(tw, th, msaa, if view.psx { wgpu::FilterMode::Nearest } else { wgpu::FilterMode::Linear });
        self.sync_materials(scene);
        self.sync_meshes(scene);
        let (structure, placement) = scene.revision();
        let edited = scene.edited();
        if self.shown_key != scene.shown_key() {
            // Everything made for the objects on view is made again.
            self.shown_key = scene.shown_key();
            self.inst_key = (0, 0);
            self.help_key = None;
            self.x.ol_key = None;
            self.bundle = None;
            self.frame_keys.clear();
        }
        let fk = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (structure, placement, self.mat_sig, self.mesh_epoch, tw, th, scene.selection_key(), fp.work_y.to_bits()).hash(&mut h);
            for f in fp.cam.view_proj(tw as f32 / th as f32).to_cols_array().iter().chain(fp.cam.eye().to_array().iter()) {
                f.to_bits().hash(&mut h);
            }
            (
                view.shading,
                view.psx,
                view.psx_res,
                view.grid,
                view.wire,
                view.game,
                view.colors_on,
                view.xray,
                view.helpers,
                view.colliders,
                view.transparent,
            )
                .hash(&mut h);
            (fp.hover.vert, fp.hover.edge, fp.hover.face).hash(&mut h);
            let t = fp.transient;
            for v in [&t.lines, &t.tris, &t.lines_top, &t.tris_top] {
                v.len().hash(&mut h);
                bytemuck::cast_slice::<HVert, u8>(v).hash(&mut h);
            }
            format!("{:?}", scene.environment()).hash(&mut h);
            h.finish()
        };
        while self.frame_keys.len() <= self.slot {
            self.frame_keys.push(0);
        }
        if self.frame_keys[self.slot] == fk && !self.x.animating && view.active_filter().is_none() && self.tex_id.is_some() {
            return self.tex_id;
        }
        self.frame_keys[self.slot] = fk;
        let changed_struct = self.inst_key.0 != structure;
        let changed_xf = self.inst_key.1 != placement;
        if changed_struct || changed_xf || self.world.len() != scene.count() {
            self.world = scene.worlds().to_vec();
            if changed_struct || self.vis.len() != scene.count() {
                self.vis = scene.shown();
            }
            let insts: Vec<Inst> = self
                .world
                .par_iter()
                .map(|m| {
                    let n = m.inverse().transpose();
                    Inst { model: m.to_cols_array(), nrm: n.to_cols_array() }
                })
                .collect();
            if insts.len() > self.inst_cap || self.g0.is_none() {
                self.inst_cap = insts.len().max(1).next_power_of_two();
                self.inst = self.g.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("inst"),
                    size: (self.inst_cap * 128) as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.g0 = None;
                self.inst_epoch += 1;
            }
            if !insts.is_empty() {
                self.g.queue.write_buffer(&self.inst, 0, bytemuck::cast_slice(&insts));
            }
            self.lights = scene
                .lamps(&self.world, &self.vis, MAX_LIGHTS)
                .into_iter()
                .map(|l| {
                    let c = lin3(l.color).map(|c| c * l.energy * 6.0);
                    (
                        l.at.extend(l.range).to_array(),
                        [c[0], c[1], c[2], f32::from(l.spot)],
                        l.facing.extend(l.angle.to_radians().cos()).to_array(),
                    )
                })
                .collect();
            self.inst_key = (structure, placement);
        }
        self.run_skins(scene);
        let aspect = tw as f32 / th as f32;
        let vp = fp.cam.view_proj(aspect);
        let eye = fp.cam.eye();
        let env = scene.environment();
        // Top, Front and Side stay evenly lit: their eye sits 500 units out, so game fog would hide everything.
        let game = view.game && !fp.cam.is_axis_view();
        let headlight = if view.side_light {
            (fp.cam.up() * 0.9 - fp.cam.right() * 0.7 - fp.cam.forward()).normalize_or_zero()
        } else {
            (eye + Vec3::new(1.0, 2.0, 0.5) * if fp.cam.is_ortho() { 20.0 } else { 1.0 } - fp.cam.target).normalize_or_zero()
        };
        let sun = (-env.sun_dir()).normalize_or_zero();
        let sunl = if env.sun.on { env.sun.energy * 1.4 } else { 0.0 };
        let sc = lin3(env.sun.color);
        let ac = lin3(env.ambient);
        let fc = lin3(env.fog.color);
        let f = &env.fog;
        let v = &env.vol;
        let (fog_on, fog_mode, fog_density) = (f.on, f.exp as u32 as f32, f.density);
        let fc = fc;
        let fe = f.light_energy;
        let vol_on = game && v.on;
        let (va, ve) = (lin3(v.albedo), lin3(v.emission));
        let sun_pi = if env.sun.on { env.sun.energy * std::f32::consts::PI } else { 0.0 };
        let xo = &env.extra;
        let g_ = crate::godot_props::get;
        let post2 = {
            let adj = g_(xo, "Environment", "adjustment_enabled", 0.0) > 0.5;
            [
                g_(xo, "Environment", "tonemap_exposure", 1.0),
                if adj { g_(xo, "Environment", "adjustment_brightness", 1.0) } else { 1.0 },
                if adj { g_(xo, "Environment", "adjustment_contrast", 1.0) } else { 1.0 },
                if adj { g_(xo, "Environment", "adjustment_saturation", 1.0) } else { 1.0 },
            ]
        };
        // One colour (w is 1), or the strength of the sky's gradient or panorama in x.
        let bg = if !game {
            let c = crate::theme::BAR;
            [c.r(), c.g(), c.b(), 255].map(|v| v as f32 / 255.0)
        } else {
            let m = g_(xo, "Environment", "background_mode", 2.0) as i32;
            if m == 2 {
                [g_(xo, "Environment", "background_energy_multiplier", 1.0), 0.0, 0.0, 0.0]
            } else {
                let c = xo.get("Environment.background_color").copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
                [c[0], c[1], c[2], 1.0]
            }
        };
        let mut fv = FogWalls::default();
        for (k, f) in scene.fog_boxes(&self.world, &self.vis, 8).into_iter().take(8).enumerate() {
            let (c, e) = (lin3(f.color), lin3(f.emission));
            fv.inv[k] = f.place.inverse().to_cols_array();
            fv.col[k] = [c[0], c[1], c[2], f.density];
            fv.emi[k] = [e[0], e[1], e[2], f32::from(f.kind)];
            fv.ext[k] = [f.height_falloff, f.edge, f.height, 0.0];
            fv.n = k + 1;
        }
        let mut gl = Globals {
            view_proj: vp.to_cols_array(),
            inv_view_proj: vp.inverse().to_cols_array(),
            eye: [eye.x, eye.y, eye.z, fp.cam.is_ortho() as u32 as f32],
            psx: [view.psx as u32 as f32, tw as f32 * 0.5, th as f32 * 0.5, view.shading as f32],
            screen: [
                tw as f32,
                th as f32,
                scene.grid().max(0.0625),
                match fp.cam.view {
                    ViewName::Front | ViewName::Back => 2.0,
                    ViewName::Left | ViewName::Right => 0.0,
                    _ => 1.0,
                },
            ],
            sun_dir: if game { [sun.x, sun.y, sun.z, 1.0] } else { [headlight.x, headlight.y, headlight.z, 0.0] },
            sun_col: [sc[0] * sunl, sc[1] * sunl, sc[2] * sunl, 0.0],
            amb_col: [ac[0] * env.ambient_energy * 1.6, ac[1] * env.ambient_energy * 1.6, ac[2] * env.ambient_energy * 1.6, 0.0],
            fog_col: [fc[0] * fe, fc[1] * fe, fc[2] * fe, (game && fog_on) as u32 as f32],
            fog_p: [env.fog.near, env.fog.far, fog_density, fog_mode],
            counts: [
                if game { self.lights.len() as f32 } else { 0.0 },
                (view.grid && view.helpers) as u32 as f32,
                fp.work_y,
                view.wire as u32 as f32,
            ],
            fog2: [f.sun_scatter, f.aerial, f.sky_affect, f.strength],
            fog3: [f.height, f.height_density, f.curve, fv.n as f32],
            vol0: [va[0], va[1], va[2], if vol_on { v.density } else { 0.0 }],
            vol1: [ve[0] * v.emission_energy, ve[1] * v.emission_energy, ve[2] * v.emission_energy, v.length],
            vol2: [v.anisotropy, v.ambient_inject, v.sky_affect, vol_on as u32 as f32],
            vol3: [sc[0] * sun_pi, sc[1] * sun_pi, sc[2] * sun_pi, 0.0],
            fv_inv: fv.inv,
            fv_col: fv.col,
            fv_emi: fv.emi,
            fv_ext: fv.ext,
            post2,
            bg,
            lp: [[0.0; 4]; MAX_LIGHTS],
            lc: [[0.0; 4]; MAX_LIGHTS],
            ld: [[0.0; 4]; MAX_LIGHTS],
            post: [tone_mode(&env.tonemap), if game && env.glow { env.glow_intensity } else { 0.0 }, 0.0, 0.0],
            sky_top: [env.sky.top[0], env.sky.top[1], env.sky.top[2], 0.0],
            sky_hor: [env.sky.horizon[0], env.sky.horizon[1], env.sky.horizon[2], 0.0],
            sky_gnd: [env.sky.ground[0], env.sky.ground[1], env.sky.ground[2], 0.0],
            view: fp.cam.view_matrix().to_cols_array(),
            proj: fp.cam.proj_matrix(aspect).to_cols_array(),
            sh: self.sh,
        };
        for (i, (p, c, d)) in self.lights.iter().enumerate() {
            gl.lp[i] = *p;
            gl.lc[i] = *c;
            gl.ld[i] = *d;
        }
        self.g.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&gl));
        self.update_dyn(env, game);
        if self.g0.as_ref().map(|g| g.1 != view.psx).unwrap_or(true) {
            let bg = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("g0bg"),
                layout: &self.bgl0,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.globals.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: self.inst.as_entire_binding() },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(if view.psx { &self.samp_near } else { &self.samp_mip }),
                    },
                ],
            });
            self.g0 = Some((bg, view.psx));
        }
        self.checker_on = view.checker;
        if view.checker && self.checker_mat.is_none() {
            let picture = crate::modules::SharedTex {
                id: u32::MAX,
                name: "checker".into(),
                w: 512,
                h: 512,
                rgba: std::sync::Arc::new(material::checker_pixels(512)),
                rev: 1,
                tags: Default::default(),
            };
            let tg = self.upload_texture(&picture, false);
            self.checker_mat = Some(self.make_mat(&Material::new(0, Some(u32::MAX)), Some(&tg)));
        }
        let key =
            (structure, self.mat_sig, msaa, self.mesh_epoch, self.inst_epoch, view.psx, self.x.mat_gen ^ ((view.checker as u64) << 62));
        if self.bundle.is_none() || self.bundle_key != key {
            self.ensure_custom_pipes(msaa);
            self.record_bundle(scene, msaa);
            self.bundle_key = key;
            self.stats.bundle_rebuilds += 1;
        }
        let hk = Some((structure, placement, scene.selection_key(), view.colliders));
        if hk != self.help_key {
            let geo = scene.helpers(&self.world, &self.vis, view.colliders);
            self.hb[0].upload(&self.g, &geo.lines);
            self.hb[1].upload(&self.g, &geo.tris);
            self.hb[2].upload(&self.g, &geo.lines_top);
            self.hb[3].upload(&self.g, &geo.tris_top);
            self.help_key = hk;
        }
        let t = fp.transient;
        self.tb[0].upload(&self.g, &t.lines);
        self.tb[1].upload(&self.g, &t.tris);
        self.tb[2].upload(&self.g, &t.lines_top);
        self.tb[3].upload(&self.g, &t.tris_top);
        self.update_outlines(scene);
        if let Some((i, element)) = edited {
            let id = scene.id(i);
            self.ensure_overlay(scene, i);
            self.fill_flags(scene, i);
            let h = fp.hover;
            let hv = [
                h.vert.map(|v| v + 1).unwrap_or(0),
                h.edge.and_then(|e| self.overlays[&id].edge_index_lookup(e)).map(|i| i + 1).unwrap_or(0),
                h.face.map(|f| f + 1).unwrap_or(0),
                0,
            ];
            let point = if element == Element::Point { 7.0 } else { 4.5 };
            self.write_ov_uniform(id, self.world[i], [point, 1.8, if view.xray { 0.0 } else { -0.0004 }, 0.0], hv);
        }
        let edited = edited.map(|(i, element)| (scene.id(i), element));
        let filter = view.active_filter().cloned();
        if filter.is_some() {
            self.ensure_post(tw, th);
        }
        let tgt = self.target.as_ref().unwrap();
        let pi = if msaa > 1 { 1 } else { 0 };
        let p = &self.pipes[pi];
        let bg_col = if game {
            let c = env.sky.horizon;
            [c[0] as f64, c[1] as f64, c[2] as f64]
        } else {
            [bg[0], bg[1], bg[2]].map(f64::from)
        };
        let needs_sky = game || gl.fog3[3] > 0.0;
        let (color_view, resolve) = match &tgt.msaa_view {
            Some(m) => (m, Some(&tgt.resolve_view)),
            None => (&tgt.resolve_view, None),
        };
        let g0 = &self.g0.as_ref().unwrap().0;
        let mut enc = self.g.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("build"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(if view.transparent {
                            wgpu::Color::TRANSPARENT
                        } else {
                            wgpu::Color { r: bg_col[0], g: bg_col[1], b: bg_col[2], a: 1.0 }
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &tgt.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: if filter.is_some() { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard },
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if view.transparent {
            } else if let (true, Some(mg)) = (game, &self.pano_mat) {
                pass.set_pipeline(&p.pano);
                pass.set_bind_group(0, g0, &[]);
                pass.set_bind_group(1, &mg.bg, &[]);
                pass.draw(0..3, 0..1);
            } else if needs_sky {
                pass.set_pipeline(&p.sky);
                pass.set_bind_group(0, g0, &[]);
                pass.draw(0..3, 0..1);
            }
            if let Some(b) = &self.bundle {
                pass.execute_bundles([b]);
            }
            if filter.is_none() {
                self.draw_top(&mut pass, pi, view, fp.hover, edited);
            }
        }
        if let (Some(stack), Some(post)) = (&filter, self.post.as_mut()) {
            static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
            let time = T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f32();
            post.fx.record(&mut enc, stack, &tgt.resolve_view, (tw, th), time, &post.view, false, false);
            let post = self.post.as_ref().unwrap();
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("build top"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &tgt.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.blit[pi]);
            pass.set_bind_group(0, &post.bg, &[]);
            pass.draw(0..3, 0..1);
            self.draw_top(&mut pass, pi, view, fp.hover, edited);
        }
        self.g.queue.submit([enc.finish()]);
        self.tex_id
    }

    pub(super) fn draw_top(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pi: usize,
        view: &ViewOpts,
        hover: Hover,
        edited: Option<(u32, Element)>,
    ) {
        let p = &self.pipes[pi];
        let g0 = &self.g0.as_ref().unwrap().0;
        pass.set_bind_group(0, g0, &[]);
        if view.grid && view.helpers {
            pass.set_pipeline(&p.grid);
            pass.draw(0..3, 0..1);
        }
        let draw_h = |pass: &mut wgpu::RenderPass, bufs: &[HBuf; 4], top: bool| {
            let (li, ti) = if top { (2, 3) } else { (0, 1) };
            for (k, pipe) in [(li, &p.h_lines[!top as usize]), (ti, &p.h_tris[!top as usize])] {
                if let (Some(b), n) = (&bufs[k].buf, bufs[k].n) {
                    if n > 0 {
                        pass.set_pipeline(pipe);
                        pass.set_vertex_buffer(0, b.slice(..));
                        pass.draw(0..n, 0..1);
                    }
                }
            }
        };
        if view.helpers {
            draw_h(pass, &self.hb, false);
        }
        draw_h(pass, &self.tb, false);
        if view.helpers {
            self.draw_outlines(pass, pi);
        }
        if let Some((id, element)) = edited {
            let ov = &self.overlays[&id];
            let dt = !view.xray as usize;
            pass.set_bind_group(1, &ov.bg, &[]);
            if element == Element::Face || hover.face.is_some() {
                if ov.nt > 0 {
                    pass.set_pipeline(&p.ov_tri[dt]);
                    pass.draw(0..ov.nt * 3, 0..1);
                }
            }
            if ov.ne > 0 {
                pass.set_pipeline(&p.ov_ln[dt]);
                pass.draw(0..6, 0..ov.ne);
            }
            if ov.nv > 0 {
                pass.set_pipeline(&p.ov_pt[dt]);
                pass.draw(0..6, 0..ov.nv);
            }
        }
        if view.helpers {
            draw_h(pass, &self.hb, true);
        }
        draw_h(pass, &self.tb, true);
    }

    pub(super) fn ensure_post(&mut self, w: u32, h: u32) {
        if self.post.as_ref().is_some_and(|p| p.w == w && p.h == h) {
            return;
        }
        let fx = self.post.take().map(|p| p.fx).unwrap_or_else(|| crate::screenfx::render::FxRenderer::new(&self.g));
        let tex = self.g.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("view filter"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: crate::screenfx::render::FX_FMT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let bg = self.g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blitbg"),
            layout: &self.bgl_blit,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.samp_near) },
            ],
        });
        self.post = Some(Post { fx, _tex: tex, view, w, h, bg });
    }

    pub(super) fn record_bundle(&mut self, scene: &dyn Scene, msaa: u32) {
        let mut enc = self.g.device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
            label: Some("scene"),
            color_formats: &[Some(COLOR_FMT)],
            depth_stencil: Some(wgpu::RenderBundleDepthStencil { format: DEPTH_FMT, depth_read_only: false, stencil_read_only: true }),
            sample_count: msaa,
            multiview: None,
        });
        let p = &self.pipes[if msaa > 1 { 1 } else { 0 }];
        let g0 = &self.g0.as_ref().unwrap().0;
        enc.set_bind_group(0, g0, &[]);
        let mut groups = 0u32;
        let mut tris = 0u64;
        for pass in 0..3 {
            for i in 0..scene.count() {
                if !self.vis[i] || !scene.solid(i) {
                    continue;
                }
                let Some(gm) = self.meshes.get(&scene.id(i)) else { continue };
                let Some(vb) = &gm.vb else { continue };
                let mut bound = false;
                for gr in &gm.groups {
                    let mg = if let (true, Some(c)) = (self.checker_on, self.checker_mat.as_ref()) {
                        c
                    } else {
                        gr.material.and_then(|m| self.mats.get(&m)).unwrap_or(self.default_mat.as_ref().unwrap())
                    };
                    let class = if mg.alpha == AlphaMode::Blend {
                        2
                    } else if mg.double {
                        1
                    } else {
                        0
                    };
                    if class != pass {
                        continue;
                    }
                    if !bound {
                        enc.set_vertex_buffer(0, vb.slice(..));
                        bound = true;
                    }
                    let custom = mg.custom.as_ref().and_then(|c| self.x.custom_pipes.get(&(c.src.clone(), c.alpha, c.cull_none, msaa)));
                    enc.set_pipeline(custom.unwrap_or(
                        &p.scene[match class {
                            0 => 0,
                            1 => 2,
                            _ => 3,
                        }],
                    ));
                    enc.set_bind_group(1, &mg.bg, &[]);
                    enc.draw(gr.start..gr.start + gr.count, i as u32..i as u32 + 1);
                    groups += 1;
                    tris += gr.count as u64 / 3;
                }
            }
        }
        self.stats.draw_groups = groups;
        self.stats.tris = tris;
        self.bundle = Some(enc.finish(&wgpu::RenderBundleDescriptor { label: Some("scene") }));
    }
}
