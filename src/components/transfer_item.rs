use yew::prelude::*;
use crate::models::transfer::TransferMetadata;

#[derive(Properties, PartialEq)]
pub struct Props {
    pub data: TransferMetadata,
    pub on_cancel: Callback<String>,
}

#[function_component(TransferItem)]
pub fn transfer_item(props: &Props) -> Html {
    let transfer = &props.data;
    let transfer_id = transfer.id.clone();
    let on_cancel = props.on_cancel.clone();

    let on_cancel_click = Callback::from(move |_| {
        on_cancel.emit(transfer_id.clone());
    });

    let progress = if transfer.total_chunks > 0 {
        (transfer.completed_chunks.len() as f64 / transfer.total_chunks as f64) * 100.0
    } else {
        0.0
    };

    html! {
        <div class="transfer-item">
            <button class="delete-btn" onclick={on_cancel_click}>{"×"}</button>
            <div class="file-info">
                <span class="file-name">{ &transfer.name }</span>
                <span class="file-size">{ format_size(transfer.size) }</span>
            </div>
            <div class="progress-bar-container">
                <div class="progress-bar" style={format!("width: {}%", progress)}></div>
            </div>
            <div class="status">
                { format!("{:.1}%", progress) }
            </div>
        </div>
    }
}

fn format_size(size: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if size >= GB {
        format!("{:.2} GB", size as f64 / GB as f64)
    } else if size >= MB {
        format!("{:.2} MB", size as f64 / MB as f64)
    } else if size >= KB {
        format!("{:.2} KB", size as f64 / KB as f64)
    } else {
        format!("{} B", size)
    }
}
