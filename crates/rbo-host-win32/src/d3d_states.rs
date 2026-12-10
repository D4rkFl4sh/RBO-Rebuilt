//! Group: source0x40F410 initialization. Explicit DX7/9 contracts, native setters
//! plus readback. Fixed-function perspective is a checked platform capability,
//! not a nonexistent DX9 render-state call. No claim about source game pixels.
use super::{c_void, Reply, Request, Result, Session};
use rbo_runtime::graphics::{self, RenderPlan, TexturePlan};
fn object(session: &Session, id: u32) -> Result<(usize, bool)> {
    let objects = session.objects.borrow();
    let device = objects
        .graphics
        .devices
        .get(&id)
        .ok_or("Unknown/released graphics-state device")?;
    Ok((device.pointer, device.modern))
}
fn native_state(
    pointer: usize,
    set_slot: usize,
    get_slot: usize,
    stage: Option<u32>,
    state: u32,
    value: u32,
) -> Result<i32> {
    // All buffers are own fixed DWORDs. No session borrow across native APIs.
    let result = if let Some(stage) = stage {
        type Set = unsafe extern "system" fn(*mut c_void, u32, u32, u32) -> i32;
        let set: Set = unsafe { std::mem::transmute(super::method(pointer, set_slot)) };
        unsafe { set(pointer as _, stage, state, value) }
    } else {
        type Set = unsafe extern "system" fn(*mut c_void, u32, u32) -> i32;
        let set: Set = unsafe { std::mem::transmute(super::method(pointer, set_slot)) };
        unsafe { set(pointer as _, state, value) }
    };
    if result < 0 {
        return Ok(result);
    }
    let mut actual = !value;
    let read = if let Some(stage) = stage {
        type Get = unsafe extern "system" fn(*mut c_void, u32, u32, *mut u32) -> i32;
        let get: Get = unsafe { std::mem::transmute(super::method(pointer, get_slot)) };
        unsafe { get(pointer as _, stage, state, &mut actual) }
    } else {
        type Get = unsafe extern "system" fn(*mut c_void, u32, *mut u32) -> i32;
        let get: Get = unsafe { std::mem::transmute(super::method(pointer, get_slot)) };
        unsafe { get(pointer as _, state, &mut actual) }
    };
    if read < 0 || actual != value {
        return Err(format!("Native state readback failed:state{state},expected{value},actual{actual},HRESULT{read:08x}"));
    }
    Ok(result)
}
#[cfg(test)]
mod stencil_tests {
    use super::*;
    #[repr(C)]
    struct Fake {table:*const usize,states:std::collections::BTreeMap<u32,u32>,calls:Vec<(u32,u32)>,failure:i32,mismatch:bool,reads:u32}
    unsafe extern "system" fn set(p:*mut c_void,state:u32,value:u32)->i32 {
        let f=unsafe{&mut *p.cast::<Fake>()};f.calls.push((state,value));
        if f.failure<0 {return f.failure;}f.states.insert(state,value);0
    }
    unsafe extern "system" fn get(p:*mut c_void,state:u32,out:*mut u32)->i32 {
        let f=unsafe{&mut *p.cast::<Fake>()};f.reads+=1;
        unsafe{*out=f.states[&state]^u32::from(f.mismatch);}0
    }
    #[test]
    fn stencil_state_native_roundtrip_preserves_enable_writer_and_restore_order() {
        let mut table=[0usize;59];table[57]=set as *const () as usize;table[58]=get as *const () as usize;
        let mut f=Fake{table:table.as_ptr(),states:Default::default(),calls:vec![],failure:0,mismatch:false,reads:0};
        let expected=[(57,255),(52,1),(56,3),(55,1),(56,8),(55,5),(56,3),(55,1),(52,0)];
        for (state,value) in expected {
            let RenderPlan::Native(plan)=graphics::render_state(state,value).unwrap() else {panic!("Expected native stencil state")};
            assert_eq!(plan,vec![(state,value)]);
            assert_eq!(native_state(&mut f as *mut _ as usize,57,58,None,state,value).unwrap(),0);
        }
        assert_eq!(f.calls,expected);assert_eq!(f.reads,expected.len() as u32);
        assert_eq!(f.states[&52],0);assert_eq!(f.states[&55],1);assert_eq!(f.states[&56],3);assert_eq!(f.states[&57],255);
    }
    #[test]
    fn stencil_state_native_failures_and_readback_mismatch_remain_visible() {
        let mut table=[0usize;59];table[57]=set as *const () as usize;table[58]=get as *const () as usize;
        let mut f=Fake{table:table.as_ptr(),states:Default::default(),calls:vec![],failure:0x8876086cu32 as i32,mismatch:false,reads:0};
        assert_eq!(native_state(&mut f as *mut _ as usize,57,58,None,57,255).unwrap(),f.failure);assert_eq!(f.reads,0);
        f.failure=0;f.mismatch=true;
        assert!(native_state(&mut f as *mut _ as usize,57,58,None,57,255).is_err());assert_eq!(f.reads,1);
    }
}
pub(super) fn invoke(session: &Session, request: &Request) -> Result<Reply> {
    match *request {
        Request::Direct3DRenderState {
            object: id,
            state,
            value,
        } => {
            let plan = graphics::render_state(state, value)?;
            let (pointer, modern) = object(session, id)?;
            if !modern {
                return Ok(Reply::value(
                    native_state(pointer, 20, 21, None, state, value)? as u32,
                ));
            }
            match plan {
                RenderPlan::Perspective => {
                    let supported = session
                        .objects
                        .borrow()
                        .graphics
                        .modern
                        .as_ref()
                        .ok_or("Missing HAL")?
                        .caps[15]
                        & 1
                        != 0;
                    if !supported {
                        return Err("Native HAL lacks perspective-correction capability".into());
                    }
                    // Perspective interpolation is fixed-function DX9 semantics;
                    // independent varying-RHW pixel probe verifies this capability.
                    Ok(Reply::value(0))
                }
                RenderPlan::Native(states) => {
                    for (selector, v) in states {
                        let result = native_state(pointer, 57, 58, None, selector, v)?;
                        if result < 0 {
                            return Err(format!(
                                "Native initialization state{selector} failed {result:08x}"
                            ));
                        }
                    }
                    Ok(Reply::value(0))
                }
            }
        }
        Request::Direct3DTextureState {
            object: id,
            stage,
            state,
            value,
        } => {
            let plan = graphics::texture_state(stage, state, value)?;
            let (pointer, modern) = object(session, id)?;
            if !modern {
                return Ok(Reply::value(
                    native_state(pointer, 37, 36, Some(stage), state, value)? as u32,
                ));
            }
            match plan {
                TexturePlan::Stage(selector, v) => {
                    let result = native_state(pointer, 67, 66, Some(stage), selector, v)?;
                    if result < 0 {
                        return Err(format!("Native texture stage failed {result:08x}"));
                    }
                }
                TexturePlan::Sampler(states) => {
                    for (selector, v) in states {
                        let result = native_state(pointer, 69, 68, Some(stage), selector, v)?;
                        if result < 0 {
                            return Err(format!("Native sampler state failed {result:08x}"));
                        }
                    }
                }
            }
            Ok(Reply::value(0))
        }
        _ => Err("Unsupported graphics-state request".into()),
    }
}
