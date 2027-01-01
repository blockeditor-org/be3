//! Moving object bytes (projects/be3/guides/blocks/client.md, "Objects"): the server checks access and
//! answers presigned URLs, and the bytes go straight to and from the store behind them
//! (`crate::http`), a bucket or the server's own S3 endpoint.

use std::collections::HashSet;

use be_block_protocol::{ErrorCode, MAX_OBJECT_BYTES, MAX_OBJECT_URLS, ObjectLength};
use be_block_store::ObjectStore;
use be_lib_parts::Hash;
use futures_util::StreamExt;
use uuid::Uuid;

use super::Peer;
use crate::{ClientError, http};

/// Object requests a peer has in flight at once. Natively each takes a connection of its own.
const TRANSFERS: usize = 8;

/// How many objects are fetched at a time where someone is told how far it is.
pub(super) const TOLD: usize = 64;

impl<S: ObjectStore> Peer<S> {
    /// Fetches the objects among `hashes` this device lacks, and fails with `MissingObject` for
    /// one the server has no URL for or the store no bytes. Checks that every object hashes to
    /// the hash asked for: the server is not trusted with content, and this is what stops it
    /// substituting any.
    pub async fn fetch(&self, hashes: &[Hash]) -> Result<(), ClientError> {
        self.fetch_lacking(hashes, true, None).await
    }

    /// Fetches what it can of the objects among `hashes` this device lacks, in one round of
    /// requests, leaving out those the server or the store does not have.
    pub async fn try_fetch_all(&self, hashes: &[Hash]) -> Result<(), ClientError> {
        self.fetch_lacking(hashes, false, None).await
    }

    /// Fetches what it can of the objects among `hashes` this device lacks that `holder` holds
    /// on the server, leaving out the rest: nothing of another block's is fetched.
    pub(crate) async fn try_fetch_held_by(
        &self,
        holder: Uuid,
        hashes: &[Hash],
    ) -> Result<(), ClientError> {
        self.fetch_lacking(hashes, false, Some(holder)).await
    }

    /// Fetches one object unless this device has it; answers whether it has it now.
    pub async fn try_fetch(&self, hash: Hash) -> Result<bool, ClientError> {
        self.try_fetch_all(&[hash]).await?;
        Ok(self.commits.vault().store().has(hash)?)
    }

    async fn fetch_lacking(
        &self,
        hashes: &[Hash],
        all: bool,
        holder: Option<Uuid>,
    ) -> Result<(), ClientError> {
        let store = self.commits.vault().store();
        let mut seen = HashSet::new();
        let mut missing = Vec::new();
        for hash in hashes {
            if seen.insert(*hash) && !store.has(*hash)? {
                missing.push(*hash);
            }
        }
        // No one else has what a local account lacks.
        if self.local {
            return match missing.first() {
                Some(hash) if all => Err(ClientError::MissingObject(*hash)),
                _ => Ok(()),
            };
        }
        for batch in missing.chunks(MAX_OBJECT_URLS) {
            // One a reconnect made since the last batch, if any.
            let connection = self.connection();
            let urls = self.download_urls(&connection, batch, holder).await?;
            let (dial, connection) = (self.dial.as_ref(), &connection);
            let mut downloads =
                // Owned hashes, so the stream's future is sent between threads whatever lifetimes
                // its callers hold it with.
                futures_util::stream::iter(batch.iter().copied().zip(urls).map(
                    |(hash, url)| async move {
                        match url {
                            Some(url) => connection
                                .while_open(download(hash, &url, dial))
                                .await
                                .map(|bytes| (hash, bytes)),
                            None => Ok((hash, None)),
                        }
                    },
                ))
                .buffer_unordered(TRANSFERS);
            while let Some(downloaded) = downloads.next().await {
                match downloaded? {
                    (_, Some(bytes)) => store.put(&bytes)?,
                    (hash, None) if all => return Err(ClientError::MissingObject(hash)),
                    (_, None) => continue,
                };
            }
        }
        Ok(())
    }

    /// Uploads the objects among `hashes` the server lacks.
    pub async fn push(&self, hashes: &[Hash]) -> Result<(), ClientError> {
        self.commits.vault().store().sync(hashes)?;
        self.upload(hashes).await
    }

    /// Uploads `hashes` from this device's store, those the server answers it holds already left
    /// out (`Op::ReserveUploads`). An object this device does not hold (a part it reuses by its ref
    /// alone) is asked for with no length: the server must hold it for this account, and refuses it
    /// as not found otherwise, which is `MissingObject`.
    pub(super) async fn upload(&self, hashes: &[Hash]) -> Result<(), ClientError> {
        let store = self.commits.vault().store();
        for batch in hashes.chunks(MAX_OBJECT_URLS) {
            let connection = self.connection();
            let lengths = batch
                .iter()
                .map(|hash| {
                    Ok(ObjectLength {
                        hash: *hash,
                        length: store.len(*hash)?.map(|length| length as u64),
                    })
                })
                .collect::<Result<Vec<_>, ClientError>>()?;
            let absent = lengths
                .iter()
                .find(|object| object.length.is_none())
                .map(|object| object.hash);
            let asked = crate::ask(be_block_protocol::write::<
                Vec<Option<be_block_protocol::UploadUrl>>,
                _,
            >(
                &connection,
                Some(self.organization),
                be_block_protocol::Op::ReserveUploads(lengths),
            ))
            .await;
            let urls = match (asked, absent) {
                (Err(ClientError::Refused(ErrorCode::ObjectNotFound, _)), Some(hash)) => {
                    return Err(ClientError::MissingObject(hash));
                }
                (urls, _) => urls?,
            };
            if urls.len() != batch.len() {
                return Err(ClientError::Unexpected);
            }
            let wanted: Vec<_> = batch
                .iter()
                .zip(urls)
                .filter_map(|(hash, url)| Some((*hash, url?)))
                .collect();
            // What the server lacks goes up only once its key is judged, and not outdated: whatever path asks (an outbox commit, a snapshot, a fork), what was
            // sealed offline under such a key never leaves it.
            for (hash, _) in &wanted {
                if let Some(block) = Box::pin(self.object_outdated(*hash)).await? {
                    return Err(ClientError::Outdated(block));
                }
            }
            let (dial, connection) = (self.dial.as_ref(), &connection);
            let mut uploads =
                futures_util::stream::iter(wanted.into_iter().map(|(hash, url)| async move {
                    let bytes = store.get(hash)?.ok_or(ClientError::MissingObject(hash))?;
                    let headers: Vec<(String, String)> = url
                        .headers
                        .into_iter()
                        .map(|header| (header.name, header.value))
                        .collect();
                    let put = async {
                        let put = http::put(&url.url, &headers, bytes, dial).await;
                        put.map_err(transfer_failed)
                    };
                    connection.while_open(put).await
                }))
                .buffer_unordered(TRANSFERS);
            while let Some(sent) = uploads.next().await {
                sent?;
            }
        }
        Ok(())
    }

    async fn download_urls(
        &self,
        connection: &std::sync::Arc<crate::Connection>,
        hashes: &[Hash],
        holder: Option<Uuid>,
    ) -> Result<Vec<Option<String>>, ClientError> {
        let urls = crate::ask(be_block_protocol::read::<Vec<Option<String>>, _>(
            connection,
            Some(self.organization),
            be_block_protocol::Query::DownloadUrls {
                objects: hashes.to_vec(),
                holder,
            },
        ))
        .await?;
        match urls.len() == hashes.len() {
            true => Ok(urls),
            false => Err(ClientError::Unexpected),
        }
    }
}

/// The object `hash` from `url`, checked against its hash; None when the store does not have
/// it.
async fn download(
    hash: Hash,
    url: &str,
    dial: Option<&http::Dial>,
) -> Result<Option<Vec<u8>>, ClientError> {
    match http::get(url, MAX_OBJECT_BYTES, dial).await {
        Ok(bytes) if Hash::of(&bytes) == hash => Ok(Some(bytes)),
        Ok(_) | Err(be_lib_net::http::Error::TooLarge { .. }) => Err(ClientError::Tampered(hash)),
        Err(be_lib_net::http::Error::NotFound) => Ok(None),
        Err(error) => Err(transfer_failed(error)),
    }
}

/// What a failed transfer is to the peer's callers: one that may succeed later is a lost
/// connection, which they retry or keep for later; a refusal is the store's.
fn transfer_failed(error: be_lib_net::http::Error) -> ClientError {
    match error {
        be_lib_net::http::Error::Failed(reason) => {
            ClientError::Disconnected(format!("moving an object failed: {reason}"))
        }
        error => ClientError::Refused(ErrorCode::Storage, error.to_string()),
    }
}
