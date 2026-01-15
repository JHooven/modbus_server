use std;
use rand::Rng;
use std::thread;
use std::time::Duration;
fn update_input_registers_loop(input: Arc<Mutex<HashMap<u16, u16>>>, map: Vec<ModbusRegister>) {
    thread::spawn(move || {
        let mut rng = rand::thread_rng();
        loop {
            for reg in &map {
                // Only update InputReg
                if reg.table == "InputReg" {
                    let mut m = input.lock().unwrap();
                    // Insert random values for all registers in this entry
                    for i in 0..reg.length {
                        let value: u16 = match reg.reg_type.as_str() {
                            "float32" | "uint32" => rng.gen_range(0..=1000),
                            _ => rng.gen_range(0..=100),
                        };
                        m.insert(reg.offset + i, value);
                    }
                }
            }
            thread::sleep(Duration::from_secs(15));
        }
    });
}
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
    type Exception = ExceptionCode;
    type Future = future::Ready<Result<Self::Response, Self::Exception>>;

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
use csv::ReaderBuilder;

#[derive(Debug, Clone)]
pub struct ModbusRegister {
    pub name: String,
    pub table: String,
    pub address: u16,
    pub offset: u16,
    pub length: u16,
    pub reg_type: String,
    pub units: String,
    pub scale: f32,
    pub notes: String,
}

pub fn parse_modbus_map(path: &str) -> anyhow::Result<Vec<ModbusRegister>> {
    let mut rdr = ReaderBuilder::new().has_headers(true).from_path(path)?;
    let mut regs = Vec::new();
    for result in rdr.records() {
        let record = result?;
        regs.push(ModbusRegister {
            name: record[0].to_string(),
            table: record[1].to_string(),
            address: record[2].parse().unwrap_or(0),
            offset: record[3].parse().unwrap_or(0),
            length: record[4].parse().unwrap_or(0),
            reg_type: record[5].to_string(),
            units: record[6].to_string(),
            scale: record[7].parse().unwrap_or(1.0),
            notes: record.get(8).unwrap_or("").to_string(),
        });
    }
    Ok(regs)
}

// ...existing code...

pub async fn run() -> anyhow::Result<()> {
    let addr: SocketAddr = "0.0.0.0:1502".parse()?;
    let listener = TcpListener::bind(addr).await?;
    println!("Modbus TCP server listening on {}", addr);

    // Parse modbus_map.csv
    let map = parse_modbus_map("modbus_map.csv")?;
    
    // Initialize input registers with all addresses from the map
    let mut input_map = HashMap::new();
    for reg in &map {
        if reg.table == "InputReg" {
            // Initialize all registers for this entry
            for i in 0..reg.length {
                input_map.insert(reg.offset + i, 0);
            }
        }
    }
    let input = Arc::new(Mutex::new(input_map));
    let holding = Arc::new(Mutex::new(HashMap::new()));

    // Start the random update loop
    update_input_registers_loop(input.clone(), map.clone());

    let server = Server::new(listener);
    let on_connected = move |stream: TcpStream, _peer: SocketAddr| {
        let service = ExampleService {
            input: input.clone(),
            holding: holding.clone(),
        };
        async move { Ok(Some((service, stream))) }
    };
    let on_process_error = |err| eprintln!("connection error: {err}");
    server.serve(&on_connected, on_process_error).await?;
    Ok(())
}
