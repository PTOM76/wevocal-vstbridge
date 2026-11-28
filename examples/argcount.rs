//! 名前の一覧（標準入力）のうち、32 ビットの引数の数が 0 のものを出す（調査用）
fn main() {
    for l in std::io::stdin().lines() {
        let n = l.unwrap();
        if vstbridge::host_stubs::arg_count(n.trim()) == 0 {
            println!("{}", n.trim());
        }
    }
}
