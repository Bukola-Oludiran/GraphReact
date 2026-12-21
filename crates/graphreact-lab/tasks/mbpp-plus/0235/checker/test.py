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


inputs = [[10], [20], [30], [999999999], [1000000000], [1000000001], [False], [True], [1000000002], [999999998], [49], [48], [1000000003], [999999997], [1000000004], [50], [999999996], [1000000005], [999999995], [58], [57], [59], [47], [51], [44], [46], [52], [53], [43], [89], [42], [60], [90], [1000000006], [45], [61], [91], [1000000007], [999999994], [62], [92], [41], [1000000008], [54], [56], [93], [1000000009], [94], [82], [95], [55], [96], [88], [81], [999999993], [63], [80], [1000000010], [97], [83], [40], [1000000011], [999999992], [24], [99], [23], [39], [22], [84], [999999991], [98], [66], [25], [87], [85], [86], [67], [19], [68], [79], [999999990], [64], [1000000012], [69], [70], [78], [26], [72], [999999989], [21], [38], [71], [999999988], [37], [999999987], [73], [65], [28], [1000000013], [36], [18], [1000000014], [15], [27]]
results = [10, 30, 30, 1002105855, 1002105514, 1002105515, False, True, 1002105514, 1002105854, 59, 58, 1002105515, 1002105855, 1002105518, 58, 1002105854, 1002105519, 1002105851, 58, 59, 59, 47, 59, 46, 46, 62, 63, 43, 123, 42, 62, 122, 1002105518, 47, 63, 123, 1002105519, 1002105850, 62, 126, 43, 1002105514, 62, 58, 127, 1002105515, 126, 122, 127, 63, 106, 122, 123, 1002105851, 63, 122, 1002105514, 107, 123, 42, 1002105515, 1002105850, 26, 107, 31, 47, 30, 126, 1002105855, 106, 106, 27, 127, 127, 126, 107, 27, 110, 111, 1002105854, 106, 1002105518, 111, 110, 110, 26, 106, 1002105855, 31, 46, 111, 1002105854, 47, 1002105851, 107, 107, 30, 1002105519, 46, 26, 1002105518, 15, 27]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(even_bit_set_number(*inp), exp, 0)
