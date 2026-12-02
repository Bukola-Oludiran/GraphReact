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


inputs = [[7], [4], [9], [10000000], [1000000000], [999999999], [1], [2], [123456789], [99999999], [1000000001], [10000001], [3], [19], [123456790], [100000000], [99999998], [True], [999999998], [9999999], [1000000002], [20], [10000002], [10000003], [18], [16], [999999997], [17], [10000004], [100000001], [100000002], [51], [10000005], [123456791], [21], [100000003], [9999997], [999999996], [22], [10000006], [52], [23], [123456788], [9999998], [123456792], [53], [99999997], [54], [61], [99999996], [62], [15], [123456787], [9999996], [14], [24], [50], [99999995], [5], [49], [123456793], [10000007], [9999995], [10000008], [100000004], [25], [99999994], [123456794], [123456786], [68], [67], [999999995], [69], [13], [10000009], [48], [66], [123456795], [10], [6], [123456785], [60], [123456796], [100000005], [59], [12], [58], [47], [123456784], [55], [74], [99999993], [1000000003], [11], [10000010], [123456797], [123456783], [9999994], [63], [8], [75], [26], [99999991], [999999993], [9999993], [99999992], [1000000004], [29], [99]]
results = [11, 7, 13, 10000024, 1000000030, 1000000029, 3, 5, 123456816, 100000026, 1000000031, 10000025, 6, 24, 123456817, 100000027, 100000025, 3, 1000000028, 10000023, 1000000032, 25, 10000026, 10000027, 23, 21, 1000000027, 22, 10000028, 100000028, 100000029, 57, 10000029, 123456818, 26, 100000030, 10000021, 1000000026, 27, 10000030, 58, 28, 123456815, 10000022, 123456819, 59, 100000024, 60, 68, 100000023, 69, 20, 123456814, 10000020, 19, 29, 56, 100000022, 9, 55, 123456820, 10000031, 10000019, 10000032, 100000031, 30, 100000021, 123456821, 123456813, 75, 74, 1000000025, 76, 18, 10000033, 54, 73, 123456822, 14, 10, 123456812, 67, 123456823, 100000032, 66, 17, 65, 53, 123456811, 61, 81, 100000020, 1000000033, 15, 10000034, 123456824, 123456810, 10000018, 70, 12, 82, 31, 100000018, 1000000023, 10000017, 100000019, 1000000034, 35, 106]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(is_polite(*inp), exp, 0)
