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


inputs = [[18], [30], [6], [101], [997], [9973], [99991], [1000003], [102], [998], [9974], [1000004], [999], [1000005], [1000006], [1000], [9972], [9975], [996], [99992], [103], [1000007], [99993], [995], [1000008], [True], [99989], [99988], [False], [1001], [1000010], [99990], [1002], [1003], [1000009], [994], [104], [993], [84], [992], [9971], [85], [23], [99994], [83], [9970], [86], [991], [87], [1004], [24], [25], [9], [105], [9976], [1000011], [82], [106], [26], [99995], [9977], [39], [27], [10], [107], [28], [8], [88], [22], [38], [1000002], [9969], [99996], [990], [21], [7], [108], [1005], [81], [1000001], [100], [40], [20], [19], [3], [1000012], [5], [55], [89], [1000000], [37], [9968], [41], [999998], [999997], [2], [9967], [9965], [109], [1000013], [90], [99997], [9966], [99998], [999999], [111], [1006]]
results = [26, 48, 8, 0, 0, 0, 0, 0, 144, 1000, 9976, 1546020, 0, 0, 1142880, 2184, 21684, 0, 2016, 181440, 0, 0, 0, 0, 2882880, 0, 0, 171456, 0, 0, 1309248, 190944, 1344, 0, 0, 1152, 196, 0, 192, 1984, 0, 0, 0, 106836, 0, 11976, 88, 0, 0, 1512, 56, 0, 0, 0, 18480, 0, 84, 108, 28, 0, 0, 0, 0, 12, 0, 48, 14, 168, 24, 40, 1333344, 0, 215712, 1872, 0, 0, 240, 0, 0, 0, 186, 84, 36, 0, 0, 1615488, 0, 0, 0, 2460906, 0, 21600, 0, 1040448, 0, 2, 0, 0, 0, 0, 156, 0, 14592, 100000, 0, 0, 1008]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(sumofFactors(*inp), exp, 0)
