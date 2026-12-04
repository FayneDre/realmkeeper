//! The Windows calls. Every `unsafe` block is a COM or Win32 call with the
//! arguments its documentation asks for; the SAFETY comments say why.

use std::net::Ipv4Addr;
use std::path::Path;

use windows::core::{Interface, BSTR, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_BUFFER_OVERFLOW, ERROR_CANCELLED, NO_ERROR, RPC_E_CHANGED_MODE,
};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
    IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, INetFwRule, NetFwPolicy2, NetFwRule, NET_FW_ACTION_ALLOW,
    NET_FW_IP_PROTOCOL_TCP, NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE, NET_FW_RULE_DIR_IN,
};
use windows::Win32::Networking::NetworkListManager::{
    INetworkListManager, NetworkListManager, NLM_NETWORK_CATEGORY_PUBLIC,
};
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT,
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED,
};
use windows::Win32::System::Ole::IEnumVARIANT;
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows::Win32::System::Variant::{VariantClear, VARIANT, VT_DISPATCH};
use windows::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS,
    SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

use crate::{Change, Error, RuleState, GROUP};

/// COM for the current thread, for the length of one call.
struct Com {
    owned: bool,
}

impl Com {
    /// Multithreaded: the firewall and network list objects.
    fn init() -> windows::core::Result<Self> {
        Self::with(COINIT_MULTITHREADED)
    }

    fn with(mode: COINIT) -> windows::core::Result<Self> {
        // SAFETY: no reserved pointer; balanced by `CoUninitialize` in `drop`
        // when this call initialised COM on the thread.
        let hr = unsafe { CoInitializeEx(None, mode) };
        if hr == RPC_E_CHANGED_MODE {
            // The thread already uses COM in the other mode: usable as is.
            return Ok(Self { owned: false });
        }
        hr.ok()?;
        Ok(Self { owned: true })
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: matches the successful `CoInitializeEx` of `init`.
            unsafe { CoUninitialize() };
        }
    }
}

fn policy() -> windows::core::Result<INetFwPolicy2> {
    // SAFETY: documented class and interface of the firewall policy.
    unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }
}

/// Every rule of the firewall, in its order.
fn all_rules(policy: &INetFwPolicy2) -> windows::core::Result<Vec<INetFwRule>> {
    // SAFETY: plain COM calls on live interfaces.
    let rules = unsafe { policy.Rules()? };
    // SAFETY: as above; `_NewEnum` returns an `IEnumVARIANT` (documented).
    let items: IEnumVARIANT = unsafe { rules._NewEnum()? }.cast()?;
    let mut out = Vec::new();
    loop {
        let mut slot = [VARIANT::default()];
        let mut fetched = 0u32;
        // SAFETY: one slot, `fetched` receives how many were filled.
        // A failure is an error, not the end of the list: a partial list
        // would leave old rules behind or show a realm as not allowed.
        unsafe { items.Next(&mut slot, &mut fetched) }.ok()?;
        if fetched == 0 {
            break; // S_FALSE: no more rules
        }
        // SAFETY: the union is read only as the dispatch pointer its tag
        // says it holds; the variant is cleared afterwards (it owns a
        // reference, `cast` took another).
        unsafe {
            let inner = &slot[0].Anonymous.Anonymous;
            if inner.vt == VT_DISPATCH {
                if let Some(dispatch) = (*inner.Anonymous.pdispVal).as_ref() {
                    if let Ok(rule) = dispatch.cast::<INetFwRule>() {
                        out.push(rule);
                    }
                }
            }
            let _ = VariantClear(&mut slot[0]);
        }
    }
    Ok(out)
}

fn name_of(rule: &INetFwRule) -> String {
    // SAFETY: plain COM call on a live interface.
    unsafe { rule.Name() }
        .map(|n| n.to_string())
        .unwrap_or_default()
}

pub(crate) fn rules(prefix: &str) -> windows::core::Result<Vec<RuleState>> {
    let _com = Com::init()?;
    let policy = policy()?;
    // Bound here: a temporary of the tail expression would be released
    // after `_com`, once COM is gone.
    let all = all_rules(&policy)?;
    let found = all
        .iter()
        .filter_map(|rule| {
            let name = name_of(rule);
            name.starts_with(prefix).then(|| RuleState {
                // SAFETY: plain COM call on a live interface.
                enabled: unsafe { rule.Enabled() }.is_ok_and(|e| e.as_bool()),
                name,
            })
        })
        .collect();
    Ok(found)
}

/// Removes the rules of `change.remove_prefix`, then adds `change.add`.
/// Needs an administrator.
pub(crate) fn apply(change: &Change) -> windows::core::Result<()> {
    let _com = Com::init()?;
    let policy = policy()?;
    // SAFETY: plain COM calls on live interfaces below.
    let rules = unsafe { policy.Rules()? };
    // Each name once: several rules may share one, and whether `Remove`
    // takes one or all of them is not documented. Removed until `Item`
    // finds none, so neither way stops the change halfway.
    let names: std::collections::BTreeSet<String> = all_rules(&policy)?
        .iter()
        .map(name_of)
        .filter(|name| name.starts_with(&change.remove_prefix))
        .collect();
    for name in names {
        let name = BSTR::from(name.as_str());
        for _ in 0..64 {
            if unsafe { rules.Item(&name) }.is_err() {
                break; // none left with that name
            }
            unsafe { rules.Remove(&name)? };
        }
    }
    for wanted in &change.add {
        // SAFETY: documented class and interface of a firewall rule.
        let rule: INetFwRule = unsafe { CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)? };
        // SAFETY: plain COM setters; the protocol goes before the port, as
        // the API requires.
        unsafe {
            rule.SetName(&BSTR::from(wanted.name.as_str()))?;
            rule.SetDescription(&BSTR::from(wanted.description.as_str()))?;
            rule.SetGrouping(&BSTR::from(GROUP))?;
            rule.SetApplicationName(&BSTR::from(wanted.program.to_string_lossy().as_ref()))?;
            rule.SetProtocol(NET_FW_IP_PROTOCOL_TCP.0)?;
            if let Some(port) = wanted.port {
                rule.SetLocalPorts(&BSTR::from(port.to_string().as_str()))?;
            }
            rule.SetDirection(NET_FW_RULE_DIR_IN)?;
            rule.SetAction(NET_FW_ACTION_ALLOW)?;
            rule.SetProfiles(NET_FW_PROFILE2_PRIVATE.0 | NET_FW_PROFILE2_DOMAIN.0)?;
            rule.SetEnabled(true.into())?;
            rules.Add(&rule)?;
        }
    }
    Ok(())
}

pub(crate) fn public_network(ip: Ipv4Addr) -> windows::core::Result<bool> {
    let Some(adapter) = adapter_of(ip) else {
        return Ok(false);
    };
    let _com = Com::init()?;
    // SAFETY: documented class and interface of the network list.
    let list: INetworkListManager =
        unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL)? };
    // SAFETY: plain COM calls on live interfaces below.
    let connections = unsafe { list.GetNetworkConnections()? };
    loop {
        let mut slot = [None];
        let mut fetched = 0u32;
        unsafe { connections.Next(&mut slot, Some(&mut fetched))? };
        let Some(connection) = slot[0].take().filter(|_| fetched == 1) else {
            return Ok(false);
        };
        if unsafe { connection.GetAdapterId()? } == adapter {
            let category = unsafe { connection.GetNetwork()?.GetCategory()? };
            return Ok(category == NLM_NETWORK_CATEGORY_PUBLIC);
        }
    }
}

/// Id of the network adapter holding `ip`.
fn adapter_of(ip: Ipv4Addr) -> Option<GUID> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 16 * 1024u32;
    for _ in 0..4 {
        // u64 words: the list is 8-byte aligned.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let first = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: `size` is the buffer's length in bytes; on overflow it
        // receives the length needed.
        let ret = unsafe {
            GetAdaptersAddresses(u32::from(AF_INET.0), flags, None, Some(first), &mut size)
        };
        if ret == ERROR_BUFFER_OVERFLOW.0 {
            continue;
        }
        if ret != NO_ERROR.0 {
            return None;
        }
        let mut adapter = first.cast_const();
        // SAFETY: a linked list inside `buffer`, ended by null pointers, as
        // `GetAdaptersAddresses` writes it; IPv4 entries hold `SOCKADDR_IN`.
        unsafe {
            while let Some(a) = adapter.as_ref() {
                let mut unicast = a.FirstUnicastAddress.cast_const();
                while let Some(u) = unicast.as_ref() {
                    let address = u.Address.lpSockaddr.cast::<SOCKADDR_IN>();
                    if let Some(sin) = address.as_ref() {
                        if Ipv4Addr::from(sin.sin_addr.S_un.S_addr.to_ne_bytes()) == ip {
                            let name = a.AdapterName.to_string().ok()?;
                            return GUID::try_from(name.trim_matches(['{', '}'])).ok();
                        }
                    }
                    unicast = u.Next.cast_const();
                }
                adapter = a.Next.cast_const();
            }
        }
        return None;
    }
    None
}

/// Runs `exe parameters` as administrator (UAC prompt), waits for it and
/// gives its exit code. On a thread of its own in a single-threaded
/// apartment, as `ShellExecuteEx` asks (shell extensions may run there).
pub(crate) fn run_elevated(exe: &Path, parameters: &str) -> Result<u32, Error> {
    let exe = exe.to_path_buf();
    let parameters = parameters.to_owned();
    std::thread::spawn(move || {
        let _com = Com::with(COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
            .map_err(|e| Error::Failed(e.message()))?;
        shell_run_elevated(&exe, &parameters)
    })
    .join()
    .unwrap_or_else(|_| Err(Error::Failed("the elevation thread failed".into())))
}

fn shell_run_elevated(exe: &Path, parameters: &str) -> Result<u32, Error> {
    let verb = HSTRING::from("runas");
    let file = HSTRING::from(exe.as_os_str());
    let parameters = HSTRING::from(parameters);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(parameters.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: `info` is filled as documented; the strings outlive the call.
    if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
        return Err(if e.code() == ERROR_CANCELLED.to_hresult() {
            Error::Declined
        } else {
            Error::Failed(e.message())
        });
    }
    if info.hProcess.is_invalid() {
        return Err(Error::Failed("the elevated run did not start".into()));
    }
    let mut code = 0u32;
    // SAFETY: `hProcess` is ours (`SEE_MASK_NOCLOSEPROCESS`), closed once.
    let read = unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        let read = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        read
    };
    read.map_err(|e| Error::Failed(e.message()))?;
    Ok(code)
}
