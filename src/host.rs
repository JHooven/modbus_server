use std::collections::HashMap;
use std::future;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use tokio::net::{TcpListener, TcpStream};
use tokio_modbus::prelude::*;
use tokio_modbus::server::tcp::Server;
use tokio_modbus::server::Service;

#[derive(Clone)]
struct ExampleService {
    input: Arc<Mutex<HashMap<u16, u16>>>,
    holding: Arc<Mutex<HashMap<u16, u16>>>,
}

impl ExampleService {
    fn new() -> Self {
        let mut in_map = HashMap::new();
        in_map.insert(0, 42);

        let mut hold_map = HashMap::new();
        hold_map.insert(0, 100);
        hold_map.insert(1, 200);

        Self {
            input: Arc::new(Mutex::new(in_map)),
            holding: Arc::new(Mutex::new(hold_map)),
        }
    }

    fn read_regs(map: &Mutex<HashMap<u16, u16>>, addr: u16, qty: u16) -> Result<Vec<u16>, ExceptionCode> {
        let m = map.lock().unwrap();
        let mut out = Vec::with_capacity(qty as usize);
        for i in 0..qty {
            let a = addr.checked_add(i).ok_or(ExceptionCode::IllegalDataAddress)?;
            let v = *m.get(&a).ok_or(ExceptionCode::IllegalDataAddress)?;
            out.push(v);
        }
        Ok(out)
    }

    fn write_regs(map: &Mutex<HashMap<u16, u16>>, addr: u16, values: &[u16]) -> Result<(), ExceptionCode> {
        let mut m = map.lock().unwrap();
        for (i, &v) in values.iter().enumerate() {
            let a = addr.checked_add(i as u16).ok_or(ExceptionCode::IllegalDataAddress)?;
            if !m.contains_key(&a) {
                return Err(ExceptionCode::IllegalDataAddress);
            }
            m.insert(a, v);
        }
        Ok(())
    }
}

impl Service for ExampleService {
    type Request = Request<'static>;
    type Response = Response;
    type Error = ExceptionCode;
    type Future = future::Ready<Result<Self::Response, Self::Error>>;

    fn call(&self, req: Self::Request) -> Self::Future {
        let resp = match req {
            Request::ReadInputRegisters(addr, qty) => {
                Self::read_regs(&self.input, addr, qty).map(Response::ReadInputRegisters)
            }
            Request::ReadHoldingRegisters(addr, qty) => {
                Self::read_regs(&self.holding, addr, qty).map(Response::ReadHoldingRegisters)
            }
            Request::WriteSingleRegister(addr, value) => {
                Self::write_regs(&self.holding, addr, &[value]).map(|_| Response::WriteSingleRegister(addr, value))
            }
            Request::WriteMultipleRegisters(addr, values) => {
                Self::write_regs(&self.holding, addr, &values).map(|_| Response::WriteMultipleRegisters(addr, values.len() as u16))
            }
            _ => Err(ExceptionCode::IllegalFunction),
        };

        future::ready(resp)
    }
}

pub async fn run() -> anyhow::Result<()> {
    let addr: SocketAddr = "0.0.0.0:1502".parse()?;
    let listener = TcpListener::bind(addr).await?;
    println!("Modbus TCP server listening on {}", addr);

    let server = Server::new(listener);

    let on_connected = |stream: TcpStream, _peer: SocketAddr| async move {
        Ok(Some((ExampleService::new(), stream)))
    };

    let on_process_error = |err| eprintln!("connection error: {err}");

    server.serve(&on_connected, on_process_error).await?;
    Ok(())
}
