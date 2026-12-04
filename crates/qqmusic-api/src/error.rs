use thiserror::Error;

/// QQ 音乐登录请求与 MQTT 会话错误。
#[derive(Error, Debug)]
pub enum LoginError {
    #[error("网络请求失败：{0}")]
    NetworkError(#[from] reqwest::Error),
    #[error("登录已被用户取消")]
    TencentLoginCanceled,
    #[error("QQ 音乐登录失败")]
    TencentLoginFailed,
    #[error("QQ 音乐登录失败（错误码 {code}）：{detail}")]
    TencentLoginServerError { code: i64, detail: String },
    #[error("MQTT 登录链路失败：{0}")]
    TencentMqttLogin(String),
    #[error("登录响应字段缺失或非法：`{0}`")]
    InvalidLoginTokenField(&'static str),
}

pub type LoginResult<T> = std::result::Result<T, LoginError>;
