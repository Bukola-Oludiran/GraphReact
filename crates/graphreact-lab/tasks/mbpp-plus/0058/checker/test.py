class np:
    """What these tests use of numpy, where there is no numpy.

    The tests ask whether a value is an array, and whether two values
    are close. With no numpy no value is an array. Two numbers are close
    as numpy has it: when they are equal, or when neither is infinite
    and `|out - exp| <= atol + rtol * |exp|`. Two lists or tuples are
    close when they are as long as each other and close item by item.
    Nothing else is close. Where numpy would stretch one number over a
    list, or refuse a list whose rows differ in length, this does not.
    """

    ndarray = ()
    float64 = float32 = None

    @staticmethod
    def allclose(out, exp, rtol=1e-05, atol=1e-08):
        rows = (list, tuple)
        if isinstance(out, rows) and isinstance(exp, rows):
            return len(out) == len(exp) and all(
                np.allclose(one, other, rtol, atol) for one, other in zip(out, exp)
            )
        numbers = (bool, int, float, complex)
        if not (isinstance(out, numbers) and isinstance(exp, numbers)):
            return False
        if out == exp:
            return True
        infinite = float("inf")
        try:
            if abs(out) == infinite or abs(exp) == infinite:
                return False
            return abs(out - exp) <= atol + rtol * abs(exp)
        except OverflowError:
            return False
from math import inf

def is_floats(x) -> bool:
    # check if it is float; List[float]; Tuple[float]
    if isinstance(x, float):
        return True
    if isinstance(x, (list, tuple)):
        return all(isinstance(i, float) for i in x)
    if isinstance(x, np.ndarray):
        return x.dtype == np.float64 or x.dtype == np.float32
    return False


def assertion(out, exp, atol):
    if atol == 0 and is_floats(exp):
        atol = 1e-6
    if out != exp and atol != 0:
        assert np.allclose(out, exp, rtol=1e-07, atol=atol)
    else:
        assert out == exp, f"out: {out}, exp: {exp}"


inputs = [[1, -2], [3, 2], [-10, -10], [-2, 2], [1000000000000, -1000000000000], [999999999999, -999999999999], [1000000000, -1000000000], [999999999, -999999999], [987654321, -987654321], [1000000000000, -1000000000], [-1000000000, 999999999], [-987654321, -987654321], [1000000000000, 987654321], [1000000000000, 987654322], [999999999, -1000000000000], [999999999, 999999999], [999999999999, 1000000000000], [-1000000000000, -987654321], [-1000000000000, -1000000000000], [-999999999999, -1000000000000], [987654321, 987654321], [1000000000, 999999999999], [1000000000, -1000000000000], [987654321, 987654322], [-987654319, -987654320], [-999999998, -999999999], [987654321, 1000000000000], [-1000000000, -1000000000], [1000000000000, 1000000000000], [1000000000001, -1000000000000], [1000000000000, -1000000000001], [999999999999, -987654319], [-1000000000, 987654321], [999999999999, 999999999999], [987654322, 987654322], [-987654321, -999999998], [-987654322, -987654321], [999999999, -987654321], [-1000000000000, -987654320], [-987654320, -987654320], [-999999999, -999999999], [-1000000000001, -1000000000000], [-1000000000000, 999999999], [-987654322, -1000000000000], [987654320, -1000000000000], [-987654322, -987654322], [-999999998, -1000000000000], [999999999999, -1000000000], [-987654320, -987654319], [987654321, -1000000000001], [987654321, 987654323], [1000000000000, -987654322], [-987654322, 1000000000000], [1000000000000, -1000000000002], [-1000000000000, 1000000000000], [-999999999999, -999999999999], [-1000000000002, -1000000000000], [1000000000001, -987654321], [-999999999999, -999999999998], [-999999998, -1000000000002], [-987654321, -987654322], [-987654319, -1000000000000], [1000000000000, 999999999999], [-999999998, -1000000000], [999999999999, 987654322], [-1000000000002, -1000000000002], [-1000000000000, 987654323], [1000000000000, 1000000000], [-1000000000000, -987654319], [987654321, -999999999999], [1000000000001, 987654321], [-1000000000000, 987654322], [-987654319, -1000000000002], [-987654319, -1000000000001], [999999999, -999999998], [-999999999, 987654321], [987654321, -987654322], [987654321, 1000000000], [-1000000000001, -1000000000001], [-999999999, -1000000000002], [-1000000000000, 999999998], [1000000000002, -987654319], [1000000000, 987654321], [999999998, -999999998], [-1000000001, 987654321], [999999999999, 1000000000002], [-1000000000003, -987654321], [-987654319, -987654319], [-999999998, -987654321], [-1000000001, -999999999999], [-1000000000004, -1000000000002], [1000000000002, -1000000000001], [-1000000000002, 987654322], [-987654319, -1000000000003], [-1000000000, 987654323], [-1000000000003, 1000000000000], [-1000000000, 999999999999], [-1000000001, -1000000000], [1000000000000, 1000000000001], [-1000000000003, -1000000000000], [1000000000000, -987654319], [987654320, 987654321], [-1000000000001, -1000000000002], [987654322, 987654323], [-999999997, -1000000000], [-987654319, 999999999999], [-999999997, 1000000000000], [-1000000000000, -987654322], [1000000000001, 1000000000002]]
results = [True, False, False, True, True, True, True, True, True, True, True, False, False, False, True, False, False, False, False, False, False, False, True, False, False, False, False, False, False, True, True, True, True, False, False, False, False, True, False, False, False, False, True, False, True, False, False, True, False, True, False, True, True, True, True, False, False, True, False, False, False, False, False, False, False, False, True, False, False, True, False, True, False, False, True, True, True, False, False, False, True, True, False, True, True, False, False, False, False, False, False, True, True, False, True, True, True, False, False, False, True, False, False, False, False, True, True, False, False]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(opposite_Signs(*inp), exp, 0)
