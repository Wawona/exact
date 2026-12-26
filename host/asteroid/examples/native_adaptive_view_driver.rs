//! Independent adaptive native-view and scroll fixture using shared driver.
#[path = "native_pair_driver.rs"]
mod driver;
use exact_asteroid::NativeViewRegistry;
fn main(){
    let mut registry=NativeViewRegistry::default();
    registry.register("local/watch","local-s5-watch-watch-status").unwrap();
    driver::main_with_calls_and_native_views((),registry);
}
