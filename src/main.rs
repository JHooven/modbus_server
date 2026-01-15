#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(not(target_os = "none"))]
mod host;

#[cfg(not(target_os = "none"))]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    use host::ExampleService;
    use std::sync::Arc;
    use tokio::spawn;

    // Create the shared ExampleService instance
    let service = ExampleService::new();
    let input = Arc::clone(&service.input);
    let holding = Arc::clone(&service.holding);

    // Spawn the periodic random update task
    spawn(ExampleService::periodic_random_update(input, holding));

    // Start the server (each connection gets its own ExampleService clone)
    host::run().await
}

#[cfg(target_os = "none")]
use cortex_m_rt::entry;
#[cfg(target_os = "none")]
use panic_halt as _;

#[cfg(target_os = "none")]
use stm32f4xx_hal::{pac, prelude::*, rcc::Config};
#[cfg(target_os = "none")]
// no direct Delay import needed; we use cp.SYST.delay(...)

#[cfg(target_os = "none")]
#[entry]
fn main() -> ! {
    let cp = cortex_m::Peripherals::take().unwrap();
    let dp = pac::Peripherals::take().unwrap();

    // Configure clocks
    let mut rcc = dp.RCC.freeze(Config::hsi().sysclk(48.MHz()));

    // STM32F429I-DISC1 user LED is on PG13
    let gpiog = dp.GPIOG.split(&mut rcc);
    let mut led = gpiog.pg13.into_push_pull_output();

    loop {
        led.toggle();
        for _ in 0..2_000 {
            cortex_m::asm::nop();
        }
    }
}
