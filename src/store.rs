use std::rc::Rc;
use yew::prelude::*;
use crate::models::transfer::TransferMetadata;

#[derive(PartialEq, Clone, Debug)]
pub enum ConnectionStatus {
    Disconnected,
    Connected,
}

pub enum Action {
    AddFile(web_sys::File),
    LoadTransfers(Vec<TransferMetadata>),
    UpdateProgress(String, u64),
    SetError(String),
    ClearError,
    SetConnectionStatus(ConnectionStatus),
    RemoveFile(String),
}

#[derive(PartialEq, Clone)]
pub struct GlobalState {
    pub transfers: Vec<TransferMetadata>,
    pub error: Option<String>,
    pub connection_status: ConnectionStatus,
}

impl Reducible for GlobalState {
    type Action = Action;

    fn reduce(self: Rc<Self>, action: Action) -> Rc<Self> {
        let mut next_transfers = self.transfers.clone();
        match action {
            Action::AddFile(file) => {
                let transfer = TransferMetadata::new(&file);
                // Avoid duplicates based on ID
                if !next_transfers.iter().any(|t| t.id == transfer.id) {
                    next_transfers.push(transfer);
                }
                Self {
                    transfers: next_transfers,
                    error: None,
                    connection_status: self.connection_status.clone(),
                }
                .into()
            }
            Action::LoadTransfers(transfers) => Self {
                transfers,
                error: None,
                connection_status: self.connection_status.clone(),
            }
            .into(),
            Action::UpdateProgress(id, index) => {
                if let Some(t) = next_transfers.iter_mut().find(|t| t.id == id) {
                    if !t.completed_chunks.contains(&index) {
                        t.completed_chunks.push(index);
                    }
                }
                Self {
                    transfers: next_transfers,
                    error: None,
                    connection_status: self.connection_status.clone(),
                }
                .into()
            }
            Action::SetError(err) => Self {
                transfers: next_transfers,
                error: Some(err),
                connection_status: self.connection_status.clone(),
            }
            .into(),
            Action::ClearError => Self {
                transfers: next_transfers,
                error: None,
                connection_status: self.connection_status.clone(),
            }
            .into(),
            Action::SetConnectionStatus(status) => Self {
                transfers: next_transfers,
                error: None,
                connection_status: status,
            }
            .into(),
            Action::RemoveFile(id) => {
                next_transfers.retain(|t| t.id != id);
                Self {
                    transfers: next_transfers,
                    error: None,
                    connection_status: self.connection_status.clone(),
                }
                .into()
            }
        }
    }
}
