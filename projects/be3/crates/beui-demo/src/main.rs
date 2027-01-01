use beui::reactive::view;
use beui_demo::DemoRoot;
use beui_host_window::RunOptions;

beui_host_window::main! {
    async fn main() -> Result<(), Box<dyn std::error::Error>> {
        let options = RunOptions::default()
            .saving_preferences("beui-demo")
            .opened_by_arguments();
        beui_host_window::run(options, || {
            view! {
                <DemoRoot today={beui::clock::today()} />
            }
        })
        .await
    }
}
