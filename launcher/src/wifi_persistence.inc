// Persist the already activated profile through NetworkManager. libnm is
// loaded at runtime, so a launcher without NetworkManager still starts.
use std::{ffi::{CStr, c_char, c_int, c_uint, c_void}, ptr};
type O = *mut c_void;

unsafe extern "C" {
    fn dlopen(name:*const c_char, flags:c_int)->O;
    fn dlsym(handle:O,name:*const c_char)->O;
    fn dlclose(handle:O)->c_int;
}
struct Library(O);
impl Drop for Library {fn drop(&mut self){unsafe{dlclose(self.0);}}}
struct Object {p:O, unref:unsafe extern "C" fn(O)}
impl Drop for Object {fn drop(&mut self){unsafe{(self.unref)(self.p);}}}

const FAILED:&str="Conectado, mas não foi possível lembrar a rede";

pub(super) fn remember(id:&str, password:&[u8])->Result<(), &'static str>{
    let id=std::ffi::CString::new(id).map_err(|_|FAILED)?;
    let mut psk=[0u8;65];
    if password.len()>64 {return Err(FAILED);}
    psk[..password.len()].copy_from_slice(password);
    let result=remember_nm(&id,&psk);
    for byte in &mut psk {unsafe{ptr::write_volatile(byte,0);}}
    result
}

fn remember_nm(id:&CStr, psk:&[u8;65])->Result<(), &'static str>{
    // NODELETE: GLib retains registered GObject types after closing the handle.
    let handle=unsafe{dlopen(c"libnm.so.0".as_ptr(),2|0x1000)};
    if handle.is_null(){return Err(FAILED);}
    let lib=Library(handle);
    macro_rules! load {
        ($sym:literal,$ty:ty)=>{
            {
                let p=unsafe{dlsym(lib.0,concat!($sym,"\0").as_ptr().cast())};
                if p.is_null(){return Err(FAILED);}
                unsafe{std::mem::transmute::<O,$ty>(p)}
            }
        }
    }
    let new=load!("nm_client_new",unsafe extern "C" fn(O,*mut O)->O);
    let by_uuid=load!("nm_client_get_connection_by_uuid",unsafe extern "C" fn(O,*const c_char)->O);
    let setting=load!("nm_connection_get_setting_connection",unsafe extern "C" fn(O)->O);
    let security=load!("nm_connection_get_setting_wireless_security",unsafe extern "C" fn(O)->O);
    let unref=load!("g_object_unref",unsafe extern "C" fn(O));
    let set=load!("g_object_set",unsafe extern "C" fn(O,*const c_char,...));
    let commit=load!("nm_remote_connection_commit_changes",unsafe extern "C" fn(O,c_int,O,*mut O)->c_int);

    unsafe {
        let client=new(ptr::null_mut(),ptr::null_mut());
        if client.is_null(){return Err(FAILED);}
        let client=Object{p:client,unref};
        let profile=by_uuid(client.p,id.as_ptr());
        if profile.is_null(){return Err(FAILED);}
        let c=setting(profile);
        if c.is_null(){return Err(FAILED);}
        if psk[0]!=0 {
            let s=security(profile);
            if s.is_null(){return Err(FAILED);}
            set(s,c"psk".as_ptr(),psk.as_ptr().cast::<c_char>(),
                c"psk-flags".as_ptr(),0 as c_uint,ptr::null::<c_char>());
        }
        set(c,c"autoconnect".as_ptr(),1 as c_int,ptr::null::<c_char>());
        if commit(profile,1,ptr::null_mut(),ptr::null_mut())==0 {return Err(FAILED);}
    }
    Ok(())
}

