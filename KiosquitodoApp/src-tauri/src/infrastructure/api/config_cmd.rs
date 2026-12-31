//! Commands Tauri del módulo de configuración del sistema: rutas, preferencias,
//! PIN, token de MP en keyring, carpeta de backups, autostart y backups.
//! El sync de pagos con Mercado Pago sigue DIFERIDO (P16 sin MP).

use crate::application::config_service::{ConfigService, ConfiguracionApp};
use crate::application::pin_service::PinService;
use crate::config::AppConfig;
use crate::errors::AppResult;
use crate::infrastructure::db::repos::ConfigSqlite;
use crate::infrastructure::db::DbConn;
use crate::infrastructure::mercadopago::client::MpApiCliente;
use crate::infrastructure::system::{autostart, backup, keyring_store};
use crate::ports::credencial_repo::CredencialRepo;
use crate::ports::mp_cliente::MpCliente;
use serde::Serialize;
use std::path::Path;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

/// DTO con las rutas resueltas (data, backups, logs y BD).
#[derive(Debug, Clone, Serialize)]
pub struct RutasApp {
    pub data_dir: String,
    pub backup_dir: String,
    pub log_dir: String,
    pub db_path: String,
}

impl From<AppConfig> for RutasApp {
    fn from(c: AppConfig) -> Self {
        let AppConfig {
            data_dir,
            backup_dir,
            log_dir,
            db_path,
        } = c;
        Self {
            data_dir: data_dir.to_string_lossy().into_owned(),
            backup_dir: backup_dir.to_string_lossy().into_owned(),
            log_dir: log_dir.to_string_lossy().into_owned(),
            db_path: db_path.to_string_lossy().into_owned(),
        }
    }
}

/// Arma el servicio de configuración con la carpeta de backups por defecto.
/// `pub(crate)` para que otros comandos (updater) lean las mismas preferencias.
pub(crate) fn servicio_config(db: &DbConn) -> Result<ConfigService<ConfigSqlite>, String> {
    let cfg = AppConfig::resolver().map_err(|e| e.to_string())?;
    Ok(ConfigService::new(
        ConfigSqlite::new(db.clone()),
        cfg.backup_dir.to_string_lossy().into_owned(),
    ))
}

/// Carpeta de backups ya persistida (o el default si nadie la cambió).
fn backup_dir_configurado(db: &DbConn) -> Result<String, String> {
    servicio_config(db)?
        .obtener()
        .map(|configuracion| configuracion.backup_dir)
        .map_err(|e| e.to_string())
}

/// Devuelve las rutas del sistema para el frontend (aprox. `/actuator/env`).
#[tauri::command]
pub fn obtener_rutas(db: State<'_, DbConn>) -> Result<RutasApp, String> {
    let cfg = AppConfig::resolver().map_err(|e| e.to_string())?;
    let mut rutas: RutasApp = cfg.into();
    rutas.backup_dir = backup_dir_configurado(db.inner())?;
    Ok(rutas)
}

/// Lee las preferencias persistidas, con defaults para las claves ausentes.
#[tauri::command]
pub fn obtener_configuracion(db: State<'_, DbConn>) -> Result<ConfiguracionApp, String> {
    servicio_config(db.inner())?
        .obtener()
        .map_err(|e| e.to_string())
}

/// Guarda las preferencias y devuelve el estado ya normalizado.
#[tauri::command]
pub fn guardar_configuracion(
    db: State<'_, DbConn>,
    configuracion: ConfiguracionApp,
) -> Result<ConfiguracionApp, String> {
    let guardada = servicio_config(db.inner())?
        .guardar(&configuracion)
        .map_err(|e| e.to_string())?;
    log::info!(
        "Configuración guardada: sync {} min, inactividad {} min, sonidos {}",
        guardada.sync_intervalo_minutos,
        guardada.inactividad_minutos,
        guardada.sonidos_activos
    );
    Ok(guardada)
}

/// Arma el servicio de PIN sobre la misma BD de configuración.
fn servicio_pin(db: &DbConn) -> PinService<ConfigSqlite> {
    PinService::new(ConfigSqlite::new(db.clone()))
}

/// ¿Hay un PIN configurado? Nunca devuelve el hash ni el salt.
#[tauri::command]
pub fn pin_configurado(db: State<'_, DbConn>) -> Result<bool, String> {
    servicio_pin(db.inner())
        .configurado()
        .map_err(|e| e.to_string())
}

/// Guarda un PIN nuevo (4-6 dígitos) como hash + salt. Devuelve solo el estado.
#[tauri::command]
pub fn establecer_pin(db: State<'_, DbConn>, pin: String) -> Result<bool, String> {
    let svc = servicio_pin(db.inner());
    svc.establecer(&pin).map_err(|e| e.to_string())?;
    log::info!("PIN configurado (hash SHA-256 con salt)");
    svc.configurado().map_err(|e| e.to_string())
}

/// Compara el PIN ingresado. Devuelve `true` solo si coincide; nunca el hash.
#[tauri::command]
pub fn verificar_pin(db: State<'_, DbConn>, pin: String) -> Result<bool, String> {
    let correcto = servicio_pin(db.inner())
        .verificar(&pin)
        .map_err(|e| e.to_string())?;
    if correcto {
        log::info!("Desbloqueo por PIN correcto");
    } else {
        log::warn!("Intento de desbloqueo con PIN incorrecto");
    }
    Ok(correcto)
}

/// Quita el PIN y, con él, el bloqueo por inactividad.
#[tauri::command]
pub fn eliminar_pin(db: State<'_, DbConn>) -> Result<(), String> {
    servicio_pin(db.inner())
        .eliminar()
        .map_err(|e| e.to_string())?;
    log::info!("PIN eliminado");
    Ok(())
}

/// Abre el keyring del sistema para manejar el token de MP.
fn servicio_token() -> Result<keyring_store::KeyringCredenciales, String> {
    keyring_store::KeyringCredenciales::new().map_err(|e| e.to_string())
}

/// ¿Hay un Access Token guardado? Nunca devuelve el token.
#[tauri::command]
pub fn token_mp_configurado() -> Result<bool, String> {
    Ok(servicio_token()?
        .obtener_token()
        .map_err(|e| e.to_string())?
        .is_some())
}

async fn guardar_token_validado<C: CredencialRepo, M: MpCliente>(
    credenciales: &C,
    mp_cliente: &M,
    token: &str,
) -> AppResult<bool> {
    let token = token.trim();
    if token.is_empty() {
        return Err("El token de Mercado Pago no puede estar vacío".into());
    }
    mp_cliente.validar_token(token).await?;
    credenciales.guardar_token(token)?;
    Ok(true)
}

/// Valida el token contra MP antes de guardarlo en el keyring cifrado.
#[tauri::command]
pub async fn guardar_token_mp(
    token: String,
    mp_cliente: State<'_, MpApiCliente>,
) -> Result<bool, String> {
    let credenciales = servicio_token()?;
    let guardado = guardar_token_validado(&credenciales, mp_cliente.inner(), &token)
        .await
        .map_err(|e| e.to_string())?;
    log::info!("Access Token de MP validado y guardado en el keyring (valor no registrado)");
    Ok(guardado)
}

/// Elimina el token del keyring. No falla si ya estaba ausente.
#[tauri::command]
pub fn eliminar_token_mp() -> Result<(), String> {
    servicio_token()?
        .eliminar_token()
        .map_err(|e| e.to_string())?;
    log::info!("Access Token de MP eliminado del keyring");
    Ok(())
}

/// Abre el diálogo nativo; devuelve la carpeta elegida o `None` si cancela.
/// No persiste: el frontend la coloca en el formulario y se guarda aparte.
#[tauri::command]
pub fn seleccionar_carpeta_backups(app: AppHandle) -> Result<Option<String>, String> {
    match app.dialog().file().blocking_pick_folder() {
        Some(ruta) => {
            let ruta = ruta.into_path().map_err(|e| e.to_string())?;
            Ok(Some(ruta.to_string_lossy().into_owned()))
        }
        None => Ok(None),
    }
}

/// Crea la carpeta de copias si no existe.
fn preparar_carpeta_copias(ruta: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(ruta)
}

/// Lanza el explorador de archivos del sistema en la carpeta indicada.
fn lanzar_explorador(ruta: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer").arg(ruta).spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(ruta).spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(ruta).spawn()?;
    }
    Ok(())
}

/// Abre la carpeta configurada de copias de seguridad en el explorador.
#[tauri::command]
pub fn abrir_carpeta_backups(db: State<'_, DbConn>) -> Result<(), String> {
    let dir = backup_dir_configurado(db.inner())?;
    let ruta = Path::new(&dir);
    preparar_carpeta_copias(ruta)
        .map_err(|e| format!("No se pudo preparar la carpeta de copias: {e}"))?;
    lanzar_explorador(ruta).map_err(|e| format!("No se pudo abrir la carpeta de copias: {e}"))?;
    log::info!("Carpeta de copias abierta en el explorador");
    Ok(())
}

/// ¿Está habilitado el arranque automático al iniciar sesión?
#[tauri::command]
pub fn autostart_estado(app: AppHandle) -> Result<bool, String> {
    autostart::autostart_habilitado(&app).map_err(|e| e.to_string())
}

/// Habilita el arranque automático con Windows.
#[tauri::command]
pub fn habilitar_autostart(app: AppHandle) -> Result<(), String> {
    autostart::habilitar_autostart(&app).map_err(|e| e.to_string())
}

/// Deshabilita el arranque automático.
#[tauri::command]
pub fn deshabilitar_autostart(app: AppHandle) -> Result<(), String> {
    autostart::deshabilitar_autostart(&app).map_err(|e| e.to_string())
}

/// Crea un backup manual (VACUUM INTO) y devuelve la ruta generada.
#[tauri::command]
pub fn crear_backup_manual(db: State<'_, DbConn>) -> Result<String, String> {
    let dir = backup_dir_configurado(db.inner())?;
    let ruta = backup::crear_backup(db.inner(), Path::new(&dir)).map_err(|e| e.to_string())?;
    let ruta = ruta.to_string_lossy().into_owned();
    log::info!("Backup manual creado en {}", ruta);
    Ok(ruta)
}

/// Prueba aislada del backup diario: crea el de hoy o devuelve `None` si ya
/// existe. Es la misma función que se llama al arrancar.
#[tauri::command]
pub fn verificar_backup_diario(db: State<'_, DbConn>) -> Result<Option<String>, String> {
    let dir = backup_dir_configurado(db.inner())?;
    let ruta = backup::backup_diario_si_necesario(db.inner(), Path::new(&dir))
        .map_err(|e| e.to_string())?;
    Ok(ruta.map(|r| r.to_string_lossy().into_owned()))
}

/// Elimina backups más viejos que `retencion_dias`; devuelve cuántos borró.
#[tauri::command(rename_all = "snake_case")]
pub fn limpiar_backups_viejos(db: State<'_, DbConn>, retencion_dias: u32) -> Result<usize, String> {
    let dir = backup_dir_configurado(db.inner())?;
    backup::limpiar_backups_viejos(Path::new(&dir), retencion_dias).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::pago::PagoMp;
    use crate::errors::{AppError, MENSAJE_TOKEN_MP_INVALIDO};
    use std::future::Future;
    use std::sync::Mutex;

    #[derive(Default)]
    struct RepoTokenMock {
        guardado: Mutex<Option<String>>,
    }

    impl CredencialRepo for RepoTokenMock {
        fn guardar_token(&self, token: &str) -> AppResult<()> {
            *self.guardado.lock().unwrap() = Some(token.to_owned());
            Ok(())
        }

        fn obtener_token(&self) -> AppResult<Option<String>> {
            Ok(self.guardado.lock().unwrap().clone())
        }

        fn eliminar_token(&self) -> AppResult<()> {
            *self.guardado.lock().unwrap() = None;
            Ok(())
        }
    }

    struct ClienteTokenMock {
        valido: bool,
    }

    impl MpCliente for ClienteTokenMock {
        fn validar_token(&self, _access_token: &str) -> impl Future<Output = AppResult<()>> + Send {
            let valido = self.valido;
            async move {
                if valido {
                    Ok(())
                } else {
                    Err(AppError::MpTokenInvalido)
                }
            }
        }

        async fn buscar_pagos(
            &self,
            _access_token: &str,
            _desde: &str,
            _hasta: &str,
        ) -> AppResult<Vec<PagoMp>> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn preparar_carpeta_copias_crea_directorios() {
        let dir = std::env::temp_dir()
            .join(format!("kiosco_copias_{}", std::process::id()))
            .join("sub");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
        preparar_carpeta_copias(&dir).unwrap();
        assert!(dir.is_dir());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[tokio::test]
    async fn token_invalido_no_se_guarda_y_no_expone_el_secreto() {
        let credenciales = RepoTokenMock::default();
        let cliente = ClienteTokenMock { valido: false };
        let secreto = "APP_USR-token-secreto-no-loguear";

        let error = guardar_token_validado(&credenciales, &cliente, secreto)
            .await
            .unwrap_err();
        let mensaje = error.to_string();

        assert_eq!(mensaje, MENSAJE_TOKEN_MP_INVALIDO);
        assert!(!mensaje.contains(secreto));
        assert!(credenciales.guardado.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn token_valido_se_guarda_recortado() {
        let credenciales = RepoTokenMock::default();
        let cliente = ClienteTokenMock { valido: true };

        let guardado = guardar_token_validado(&credenciales, &cliente, "  APP_USR-valido  ")
            .await
            .unwrap();

        assert!(guardado);
        assert_eq!(
            credenciales.guardado.lock().unwrap().as_deref(),
            Some("APP_USR-valido")
        );
    }

    #[tokio::test]
    async fn token_vacio_no_se_guarda() {
        let credenciales = RepoTokenMock::default();
        let cliente = ClienteTokenMock { valido: true };

        assert!(guardar_token_validado(&credenciales, &cliente, "   ")
            .await
            .is_err());
        assert!(credenciales.guardado.lock().unwrap().is_none());
    }
}
