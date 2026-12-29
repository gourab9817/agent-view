// Regression guard for accidental network clients or non-loopback binds in runtime code.
import test from "node:test";
import assert from "node:assert/strict";
import {readdirSync,readFileSync} from "node:fs";
import {execFileSync} from "node:child_process";
test("runtime network surface stays local",()=>{
  const deps=execFileSync("cargo",["tree","--workspace","--edges","normal","--locked","--offline","--prefix","none"],{encoding:"utf8"});
  assert.doesNotMatch(deps,/^(?:reqwest|ureq|surf|isahc|curl|tungstenite|tonic|postgres-native-tls) v/m);
  for(const crate of ["acb","adapters","core","store","hook"]){
    const root="crates/"+crate+"/src/";
    for(const file of readdirSync(root,{recursive:true}).filter(f=>f.endsWith(".rs")&&f!=="simulation.rs")){
      const text=readFileSync(root+file,"utf8").split("#[cfg(test)]\nmod tests")[0];
      assert.doesNotMatch(text,/(?:TcpStream|UdpSocket|TcpSocket|SocketAddr|hyper::client|libc::connect|ToSocketAddrs|lookup_host|Command::new\("(?:curl|wget|nc)")/u);
      for(const bind of text.matchAll(/TcpListener::bind\(([^;]+)/g))assert.match(bind[1],/Ipv4Addr::LOCALHOST/);
      for(const host of text.matchAll(/\.host\(([^)]+)\)/g))assert.equal(host[1],'"127.0.0.1"');
    }
  }
});
