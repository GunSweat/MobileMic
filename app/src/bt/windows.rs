//! RFCOMM server on Winsock. The phone finds it by the service UUID.

use crate::level::level;
use crate::mic::windows::VirtualMic;
use crate::protocol::{Aligner, HEADER, SERVICE_UUID, check_header};
use crate::queue::AudioQueue;
use crate::state::{Shared, Status};
use std::io;
use std::mem::{size_of, zeroed};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;
use windows_sys::Win32::Devices::Bluetooth::*;
use windows_sys::Win32::Networking::WinSock::*;
use windows_sys::core::GUID;

/// Sockets and the registration end with the process.
pub struct Server;

pub fn start(state: Shared) -> io::Result<Server> {
    thread::spawn(move || {
        if let Err(message) = serve(&state) {
            state.lock().unwrap().status = Status::Error(message);
        }
    });
    Ok(Server)
}

struct Socket(SOCKET);

impl Drop for Socket {
    fn drop(&mut self) {
        // SAFETY: this struct owns the handle.
        unsafe { closesocket(self.0) };
    }
}

impl Socket {
    /// Returns false when the link is closed or broken.
    fn read_exact(&self, buf: &mut [u8]) -> bool {
        let mut done = 0;
        while done < buf.len() {
            let n = self.read(&mut buf[done..]);
            if n == 0 {
                return false;
            }
            done += n;
        }
        true
    }

    /// 0 means closed, broken or timed out.
    fn read(&self, buf: &mut [u8]) -> usize {
        // SAFETY: the pointer and length describe `buf`.
        let n = unsafe { recv(self.0, buf.as_mut_ptr(), buf.len() as i32, 0) };
        usize::try_from(n).unwrap_or(0)
    }

    fn set_option(&self, level: i32, name: i32, value: u32) -> io::Result<()> {
        // SAFETY: the option value is a u32 and its size is passed along.
        check(unsafe {
            setsockopt(
                self.0,
                level,
                name,
                (&raw const value).cast(),
                size_of::<u32>() as i32,
            )
        })
    }

    fn shutdown(&self) {
        // SAFETY: the handle is open.
        unsafe { shutdown(self.0, SD_BOTH) };
    }
}

fn check(result: i32) -> io::Result<()> {
    if result == SOCKET_ERROR {
        // SAFETY: no preconditions.
        return Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }));
    }
    Ok(())
}

/// Opens the server and announces it under our service UUID.
fn listen_and_register() -> io::Result<Socket> {
    // SAFETY: plain Winsock calls; every pointer refers to a local that outlives its call.
    unsafe {
        let mut data: WSADATA = zeroed();
        let code = WSAStartup(0x0202, &mut data);
        if code != 0 {
            return Err(io::Error::from_raw_os_error(code));
        }
        let handle = socket(i32::from(AF_BTH), SOCK_STREAM, BTHPROTO_RFCOMM as i32);
        if handle == INVALID_SOCKET {
            return Err(io::Error::from_raw_os_error(WSAGetLastError()));
        }
        let server = Socket(handle);
        // Only paired devices may connect.
        server.set_option(SOL_RFCOMM as i32, SO_BTH_AUTHENTICATE as i32, 1)?;

        let mut address = SOCKADDR_BTH {
            addressFamily: AF_BTH,
            port: u32::MAX, // BT_PORT_ANY
            ..Default::default()
        };
        let mut length = size_of::<SOCKADDR_BTH>() as i32;
        check(bind(server.0, (&raw const address).cast(), length))?;
        check(getsockname(
            server.0,
            (&raw mut address).cast(),
            &mut length,
        ))?;
        check(listen(server.0, 2))?;

        let mut uuid = GUID::from_u128(SERVICE_UUID);
        let mut name: Vec<u16> = "MobileMic\0".encode_utf16().collect();
        let mut info: CSADDR_INFO = zeroed();
        info.LocalAddr.lpSockaddr = (&raw mut address).cast();
        info.LocalAddr.iSockaddrLength = length;
        info.iSocketType = SOCK_STREAM;
        info.iProtocol = BTHPROTO_RFCOMM as i32;
        let mut query: WSAQUERYSETW = zeroed();
        query.dwSize = size_of::<WSAQUERYSETW>() as u32;
        query.lpszServiceInstanceName = name.as_mut_ptr();
        query.lpServiceClassId = &mut uuid;
        query.dwNameSpace = NS_BTH;
        query.dwNumberOfCsAddrs = 1;
        query.lpcsaBuffer = &mut info;
        check(WSASetServiceW(&query, RNRSERVICE_REGISTER, 0))?;
        Ok(server)
    }
}

fn serve(state: &Shared) -> Result<(), String> {
    let mic = VirtualMic::create(state.clone())?;
    let server = listen_and_register().map_err(|e| format!("Bluetooth: {e}. Is it turned on?"))?;
    let newest = Arc::new(AtomicU64::new(0));
    let mut current: Option<Arc<Socket>> = None;
    loop {
        let mut address = SOCKADDR_BTH::default();
        let mut length = size_of::<SOCKADDR_BTH>() as i32;
        // SAFETY: `address` has room for `length` bytes.
        let handle = unsafe { accept(server.0, (&raw mut address).cast(), &mut length) };
        if handle == INVALID_SOCKET {
            return Err("Bluetooth stopped. Restart MobileMic.".into());
        }
        let phone = Socket(handle);
        let mut header = [0u8; HEADER.len()];
        let timeout = |ms| phone.set_option(SOL_SOCKET, SO_RCVTIMEO, ms);
        if timeout(5000).is_err() || !phone.read_exact(&mut header) || !check_header(&header) {
            phone.shutdown();
            continue;
        }
        if timeout(0).is_err() {
            continue;
        }
        let phone = Arc::new(phone);
        // A new phone connection replaces the old one, which may be a dead link.
        let id = newest.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(old) = current.replace(phone.clone()) {
            old.shutdown();
        }
        let address = address.btAddr;
        state.lock().unwrap().status = Status::Connected(device_name(address));
        let (state, queue, newest) = (state.clone(), mic.queue(), newest.clone());
        thread::spawn(move || {
            receive(&phone, &state, &queue, || {
                newest.load(Ordering::SeqCst) == id
            })
        });
    }
}

fn receive(
    phone: &Socket,
    state: &Shared,
    queue: &Mutex<AudioQueue>,
    is_current: impl Fn() -> bool,
) {
    let mut aligner = Aligner::default();
    let mut buf = [0u8; 4096];
    loop {
        let n = phone.read(&mut buf);
        if n == 0 || !is_current() {
            break;
        }
        let pcm = aligner.push(&buf[..n]);
        queue.lock().unwrap().push(&pcm);
        state.lock().unwrap().level = Some((level(&pcm), Instant::now()));
    }
    let mut state = state.lock().unwrap();
    // Leave an audio error on screen, and leave a newer connection alone.
    if is_current() && matches!(state.status, Status::Connected(_)) {
        state.status = Status::Waiting;
        state.level = None;
    }
}

fn device_name(address: u64) -> String {
    // SAFETY: the struct is plain data with its size set, as the API requires.
    let found = unsafe {
        let mut info: BLUETOOTH_DEVICE_INFO = zeroed();
        info.dwSize = size_of::<BLUETOOTH_DEVICE_INFO>() as u32;
        info.Address.Anonymous.ullLong = address;
        (BluetoothGetDeviceInfo(std::ptr::null_mut(), &mut info) == 0).then_some(info.szName)
    };
    let name = found.map(|n| {
        let end = n.iter().position(|&c| c == 0).unwrap_or(n.len());
        String::from_utf16_lossy(&n[..end])
    });
    name.filter(|n| !n.is_empty())
        .unwrap_or_else(|| "phone".into())
}
