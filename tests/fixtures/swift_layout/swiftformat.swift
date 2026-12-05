struct Ledger<Entry> {
    let names = [
        "alpha",
        "bravo",
    ]

    func totalOfEveryEntryAgain(inTheLedger ledger: [Entry],
                                startingFrom start: Int) -> Int where Entry: Equatable
    {
        ledger.count + start
    }

    func apply(_ label: String, _ body: (Int, Int) -> Int) -> Int {
        body(label.count, 2)
    }

    func run() -> Int {
        apply("a label long enough to push this trailing closure past the width") { first, second in
            first + second
        }
    }

    func runAgain() -> Int {
        apply("short") {
            first, _ in if first > 3 {
                return first
            } else {
                return 0
            }
        }
    }
}
