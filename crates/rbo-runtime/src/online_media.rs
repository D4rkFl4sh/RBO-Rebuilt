//! Confirmed-only presentation for already established native resources.
//! Guest-visible allocation, readback and lock contracts remain separate.
use crate::services::Reply;
use crate::{Request, Result};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaObject {
    DrawRoot,
    SoundRoot,
    SoundNotify,
    Device,
    Surface,
    SoundBuffer,
}

/// Guest-owned render metadata copied at submission time. The native renderer
/// must not read a later (possibly speculative) guest stack or camera.
#[derive(Clone, Copy, Default)]
pub struct MediaContext {
    pub scene: Option<u32>,
    pub camera: [f32; 2],
    pub metadata: crate::presentation::Metadata,
}

#[derive(Clone, Default)]
pub(crate) struct MediaJournal {
    objects: Arc<BTreeMap<u32, MediaObject>>,
    frames: BTreeMap<u64, Arc<Vec<Arc<(Request, MediaContext)>>>>,
}

// D16 render targets expose no stencil plane. The modern renderer returns
// D3DERR_INVALIDCALL for this exact source clear, which 0040F1B0 records.
fn expected_media_result(request: &Request) -> u32 {
    match request {
        Request::Direct3DClear { flags: 4, stencil: 0xff, .. } => 0x8876086c,
        _ => 0,
    }
}

impl MediaJournal {
    pub(crate) fn new(objects: BTreeMap<u32, MediaObject>) -> Result<Self> {
        for &object in objects.keys() {
            crate::com32::object_index(object)?;
        }
        Ok(Self {
            objects: Arc::new(objects),
            frames: BTreeMap::new(),
        })
    }

    pub(crate) fn check_resources(
        &self,
        resources: &super::resources::MediaResources,
    ) -> Result<()> {
        resources.check_bindings(&self.objects)
    }

    fn require(&self, object: u32, kind: MediaObject) -> Result<()> {
        if self.objects.get(&object) != Some(&kind) {
            return Err("Unregistered native media identity".into());
        }
        Ok(())
    }

    /// Only source methods with no guest output other than HRESULT are deferred.
    /// Calls are applied in original order, including the draw state and target
    /// changes. A native failure terminates the session at confirmation.
    pub(crate) fn enqueue(
        &mut self,
        frame: u64,
        request: &Request,
        context: MediaContext,
    ) -> Result<Option<Reply>> {
        use MediaObject::*;
        match request {
            Request::OnlineTextureCreate { parent, object, .. } | Request::OnlineSurfaceCreate { parent, object, .. } => {
                self.require(*parent, DrawRoot)?;
                crate::com32::object_index(*object)?;
                if self.objects.contains_key(object) {
                    return Err("Duplicate speculative texture identity".into());
                }
            }
            Request::OnlineTextureRelease { object } | Request::OnlineSurfaceRelease { object } => self.require(*object, Surface)?,
            Request::OnlineSoundCreate { parent, object, .. } => {
                self.require(*parent, SoundRoot)?;
                crate::com32::object_index(*object)?;
                if self.objects.contains_key(object) {
                    return Err("Duplicate speculative sound identity".into());
                }
            }
            Request::OnlineSoundDuplicate {
                parent,
                source,
                object,
            } => {
                self.require(*parent, SoundRoot)?;
                self.require(*source, SoundBuffer)?;
                crate::com32::object_index(*object)?;
                if self.objects.contains_key(object) {
                    return Err("Duplicate speculative sound identity".into());
                }
            }
            Request::OnlineSoundRelease { object } => self.require(*object, SoundBuffer)?,
            Request::OnlineNotifyCreate { object, sound } => {
                self.require(*sound, SoundBuffer)?;
                crate::com32::object_index(*object)?;
                if self.objects.contains_key(object) {
                    return Err("Duplicate speculative notification identity".into());
                }
            }
            Request::OnlineNotifyRelease { object } => self.require(*object, SoundNotify)?,
            Request::Direct3DSetTransform { object, .. }
            | Request::Direct3DSetViewport { object, .. }
            | Request::Direct3DDisableStencil { object }
            | Request::Direct3DRenderState { object, .. }
            | Request::Direct3DTextureState { object, .. }
            | Request::Direct3DScene { object, .. }
            | Request::Direct3DClear { object, .. }
            | Request::Direct3DIndexedQuad { object, .. }
            | Request::Direct3DIndexedTriangle { object, .. }
            | Request::Direct3DClearTexture { object } => self.require(*object, Device)?,
            Request::Direct3DBindTexture { object, texture } => {
                self.require(*object, Device)?;
                self.require(*texture, Surface)?;
            }
            Request::Direct3DBindRenderTarget { object, surface } => {
                self.require(*object, Device)?;
                self.require(*surface, Surface)?;
            }
            Request::DrawSurfaceClearBlack { object }
            | Request::OnlineTextureUpload { object, .. } => self.require(*object, Surface)?,
            Request::DrawSurfaceCopy { object, source, .. }
            | Request::DrawSurfacePresent { object, source, .. } => {
                self.require(*object, Surface)?;
                self.require(*source, Surface)?;
            }
            Request::OnlineAudioWrite { object, .. }
            | Request::SetSoundPosition { object, .. }
            | Request::SetSoundVolume { object, .. }
            | Request::PlaySoundBuffer { object }
            | Request::PlaySoundBufferOnce { object }
            | Request::StopSoundBuffer { object } => self.require(*object, SoundBuffer)?,
            _ => return Ok(None),
        }
        if self.frames.get(&frame).map_or(0, |commands| commands.len()) >= 32768
            || (!self.frames.contains_key(&frame) && self.frames.len() >= 192)
        {
            return Err("Unconfirmed media command budget exhausted".into());
        }
        let commands = self.frames.entry(frame).or_default();
        Arc::make_mut(commands).push(Arc::new((request.clone(), context)));
        match request {
            Request::OnlineTextureCreate { object, .. } | Request::OnlineSurfaceCreate { object, .. } => {
                Arc::make_mut(&mut self.objects).insert(*object, Surface);
            }
            Request::OnlineSoundCreate { object, .. }
            | Request::OnlineSoundDuplicate { object, .. } => {
                Arc::make_mut(&mut self.objects).insert(*object, SoundBuffer);
            }
            Request::OnlineNotifyCreate { object, .. } => {
                Arc::make_mut(&mut self.objects).insert(*object, SoundNotify);
            }
            Request::OnlineTextureRelease { object }
            | Request::OnlineSurfaceRelease { object }
            | Request::OnlineSoundRelease { object }
            | Request::OnlineNotifyRelease { object } => {
                Arc::make_mut(&mut self.objects).remove(object);
            }
            _ => {}
        }
        Ok(Some(Reply::value(expected_media_result(request))))
    }

    pub(crate) fn discard_confirmed(&mut self, before: u64) {
        self.frames = self.frames.split_off(&before);
    }

    pub(crate) fn flush(
        &mut self,
        before: u64,
        mut invoke: impl FnMut(&Request, MediaContext) -> Result<Reply>,
    ) -> Result<usize> {
        let mut count = 0;
        while let Some((&frame, _)) = self.frames.first_key_value() {
            if frame >= before {
                break;
            }
            // Remove only as a whole frame. A native error is terminal; no
            // retry may duplicate successful Play/Present commands.
            let requests = self.frames.remove(&frame).unwrap();
            for (index, (request, context)) in requests.iter().map(AsRef::as_ref).enumerate() {
                let describe = || format!("{request:?}").chars().take(180).collect::<String>();
                let reply = invoke(request, *context).map_err(|error| {
                    format!("Confirmed media frame={frame} command={index} {}: {error}", describe())
                })?;
                let expected = expected_media_result(request);
                if reply.value != expected || !reply.writes.is_empty() || reply.last_error.is_some() {
                    return Err(format!(
                        "Confirmed media frame={frame} command={index} {}: expected={expected:08x} actual={:08x} writes={} last_error={:?}",
                        describe(), reply.value, reply.writes.len(), reply.last_error
                    ));
                }
                count += 1;
            }
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn confirmation_reports_the_precise_command_and_rejects_unexpected_results() {
        let device = crate::com32::object_slot(0).unwrap();
        let request = Request::Direct3DClear {
            object: device,
            flags: 4,
            color: 0,
            stencil: 0xff,
        };
        let mut journal = MediaJournal::new(BTreeMap::from([(device, MediaObject::Device)])).unwrap();
        assert_eq!(journal.enqueue(3, &request, MediaContext::default()).unwrap().unwrap().value,
            0x8876086c);
        let error = journal.flush(4, |_, _| Ok(Reply::value(0))).unwrap_err();
        assert!(error.contains("frame=3 command=0 Direct3DClear"));
        assert!(error.contains("expected=8876086c actual=00000000"));
        assert_eq!(journal.flush(4, |_, _| panic!("retry of irreversible command")).unwrap(), 0);

        let request = Request::Direct3DClear { object: device, flags: 2, color: 0, stencil: 0 };
        journal.enqueue(4, &request, MediaContext::default()).unwrap();
        let error = journal.flush(5, |_, _| Ok(Reply::value(0x8876086c))).unwrap_err();
        assert!(error.contains("expected=00000000 actual=8876086c"));
    }

    #[test]
    fn rollback_replaces_speculative_draws_and_audio_and_never_replays_committed_effects() {
        let device = crate::com32::object_slot(0).unwrap();
        let sound = crate::com32::object_slot(1).unwrap();
        let mut journal = MediaJournal::new(BTreeMap::from([
            (device, MediaObject::Device),
            (sound, MediaObject::SoundBuffer),
        ]))
        .unwrap();
        journal
            .enqueue(
                0,
                &Request::Direct3DRenderState {
                    object: device,
                    state: 7,
                    value: 1,
                },
                MediaContext::default(),
            )
            .unwrap();
        let baseline = journal.clone();
        journal
            .enqueue(
                1,
                &Request::PlaySoundBufferOnce { object: sound },
                MediaContext::default(),
            )
            .unwrap();
        journal
            .enqueue(
                1,
                &Request::Direct3DClear {
                    object: device,
                    flags: 1,
                    color: 4,
                    stencil: 0,
                },
                MediaContext::default(),
            )
            .unwrap();
        let mut emitted = vec![];
        journal
            .flush(1, |r, _| {
                emitted.push(format!("{r:?}"));
                Ok(Reply::value(0))
            })
            .unwrap();
        journal = baseline;
        journal.discard_confirmed(1);
        journal
            .enqueue(
                1,
                &Request::Direct3DClear {
                    object: device,
                    flags: 1,
                    color: 9,
                    stencil: 0,
                },
                MediaContext::default(),
            )
            .unwrap();
        journal
            .enqueue(
                1,
                &Request::PlaySoundBufferOnce { object: sound },
                MediaContext::default(),
            )
            .unwrap();
        journal
            .flush(2, |r, _| {
                emitted.push(format!("{r:?}"));
                Ok(Reply::value(0))
            })
            .unwrap();
        assert_eq!(emitted.len(), 3);
        assert!(emitted[1].contains("color: 9"));
        assert!(emitted[2].contains("PlaySoundBufferOnce"));
        assert_eq!(
            journal
                .flush(2, |_, _| panic!("duplicate native effect"))
                .unwrap(),
            0
        );
        assert!(journal
            .enqueue(
                2,
                &Request::PlaySoundBuffer { object: device },
                MediaContext::default()
            )
            .is_err());
        assert!(journal
            .enqueue(
                2,
                &Request::SoundBufferStatus {
                    object: sound,
                    destination: 0
                },
                MediaContext::default()
            )
            .unwrap()
            .is_none());
    }
}
