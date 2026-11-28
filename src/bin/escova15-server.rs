//! Servidor online do Escova 15.
//!
//! Uso: escova15-server [endereço:porta] [arquivo-de-dados]
//! Padrão: 0.0.0.0:7515 e escova15-server.json na pasta atual.

use escova15::protocol::DEFAULT_PORT;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let addr = args.first().cloned().unwrap_or_else(|| format!("0.0.0.0:{}", DEFAULT_PORT));
    let data = args.get(1).cloned().unwrap_or_else(|| "escova15-server.json".into());
    match escova15::server::spawn(&addr, data.into()) {
        Ok(a) => println!("Servidor Escova 15 escutando em {} (Ctrl+C para encerrar)", a),
        Err(e) => {
            eprintln!("Não foi possível abrir {}: {}", addr, e);
            std::process::exit(1);
        }
    }
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}
