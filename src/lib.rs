use std::ffi::c_void;

pub trait FnPtr {
    type Args;

    fn address(&self) -> *mut u8;
}

macro_rules! fn_ptr {
    ($($arg:ident),*) => {
        impl<$($arg,)* R> FnPtr for fn($($arg),*) -> R {
            type Args = ($($arg,)*);
            fn address(&self) -> *mut u8 {
                *self as *const () as *mut u8
            }
        }
    }
}

macro_rules! method_ptr {
    () => {
        impl<T: 'static, R> FnPtr for for<'a> fn(&'a T) -> R {
            type Args = (&'static T,);
            fn address(&self) -> *mut u8 {
                *self as *const () as *mut u8
            }
        }
    }
}


fn_ptr!();
fn_ptr!(A1);
fn_ptr!(A1, A2);
fn_ptr!(A1, A2, A3);
fn_ptr!(A1, A2, A3, A4);
fn_ptr!(A1, A2, A3, A4, A5);
fn_ptr!(A1, A2, A3, A4, A5, A6);
fn_ptr!(A1, A2, A3, A4, A5, A6, A7);
fn_ptr!(A1, A2, A3, A4, A5, A6, A7, A8);
fn_ptr!(A1, A2, A3, A4, A5, A6, A7, A8, A9);
fn_ptr!(A1, A2, A3, A4, A5, A6, A7, A8, A9, A10);

method_ptr!();

#[cfg(target_arch = "x86_64")]
const JMP_BYTES: usize = 14;

#[cfg(target_arch = "aarch64")]
const JMP_BYTES: usize = 16;

pub struct Mock<F: FnPtr> {
    orig: F,
    _mock: F,
    overwritten: [u8; JMP_BYTES],
}

// jmp qword ptr [rip + 0]
// dq <destination>
#[cfg(target_arch = "x86_64")]
fn make_jmp(to: usize) -> [u8; 14] {
    let mut bytes = [0u8; JMP_BYTES];
    bytes[0] = 0xFF;
    bytes[1] = 0x25;
    // bytes 2..6 are zero
    bytes[6..14].copy_from_slice(&(to as u64).to_le_bytes());

    bytes
}

// ldr x16, #8
// br x16
// .quad <destination>
#[cfg(target_arch = "aarch64")]
fn make_jmp(to: usize) -> [u8; JMP_BYTES] {
    let mut bytes = [0u8; JMP_BYTES];
    bytes[0..4].copy_from_slice(&0x58000050u32.to_le_bytes());
    bytes[4..8].copy_from_slice(&0xD61F0200u32.to_le_bytes());
    bytes[8..16].copy_from_slice(&(to as u64).to_le_bytes());

    bytes
}

fn change_memory_permissions(addr: *mut u8, perms: libc::c_int) {
    unsafe {
        let page_size = libc::sysconf(libc::_SC_PAGESIZE) as usize;
        let start = addr as usize & !(page_size -1);
        let end = (addr as usize + 64 + page_size - 1) & !(page_size - 1);

        libc::mprotect(
            start as *mut c_void,
            end - start,
            perms
        );
    }
}

impl<F: FnPtr> Mock<F> {
    pub fn new(orig: F, mock: F) -> Self {
        // make .text at function orig writable
        change_memory_permissions(
            orig.address(),
            libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC
        );
        
        let mut overwritten = [0u8; JMP_BYTES];
        unsafe {
            // install trampoline
            orig.address().copy_to(overwritten.as_mut_ptr(), JMP_BYTES);
            let jump = make_jmp(mock.address() as usize);
            jump.as_ptr().copy_to(orig.address(), JMP_BYTES);
        }

        // restore original permissions
        change_memory_permissions(
            orig.address(),
            libc::PROT_READ | libc::PROT_EXEC
        );
        
        // trampoline will be in effect until this obejct drops
        Self {orig, _mock: mock, overwritten}
    }
}

impl<F: FnPtr> Drop for Mock<F> {
    fn drop(&mut self) {
        // make .text at function orig writable
        change_memory_permissions(
            self.orig.address(),
            libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC
        );
        
        unsafe {
            // uninstall trampoline
            self.overwritten.as_ptr().copy_to(self.orig.address(), JMP_BYTES);
        }

        // restore original permissions
        change_memory_permissions(
            self.orig.address(),
            libc::PROT_READ | libc::PROT_EXEC
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[inline(never)]
    fn totally_normal_function() -> u32 {
        println!("Normal function");
        return 42;
    }

    #[inline(never)]
    fn totally_normal_function_mock() -> u32 {
        println!("Mocked function");
        return 0xDEADBEEF;
    }

    struct NormalStruct {
        a: u32
    }

    impl NormalStruct {
        fn new(a: u32) -> Self {
            Self { a }
        }

        fn method(&self) -> u32 {
            println!("Normal method");
            self.a * 2
        }
    }

    #[test]
    fn works_for_free_functions() {
        assert_eq!(totally_normal_function(), 42);
        {
            let _mock = Mock::new(
                totally_normal_function as fn() -> u32,
                totally_normal_function_mock as fn() -> u32);
            assert_eq!(totally_normal_function(), 0xDEADBEEF);
        }
        assert_eq!(totally_normal_function(), 42);
    }

    #[test]
    fn works_for_methods() {
        let orig = NormalStruct::new(10);
        assert_eq!(orig.method(), 20);
        {
            let _mock = Mock::new(
                NormalStruct::method as fn(&NormalStruct) -> u32,
                |_| { println!("Mocked method"); 0xDEADBEEF }
            );
            assert_eq!(orig.method(), 0xDEADBEEF);
        }
        assert_eq!(orig.method(), 20);
    }
}
