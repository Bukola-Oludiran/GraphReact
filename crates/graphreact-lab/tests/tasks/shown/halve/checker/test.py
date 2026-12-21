def check(candidate):
    assert candidate(8) == 4
    assert candidate(7) == 3
    assert candidate(0) == 0
    assert candidate(-3) == -2
    assert candidate(4107) == 2053


check(halve)
