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


inputs = [[13], [7], [-1010], [0], [999999999989], [1572869], [982451653], [9999999967], [False], [9999999966], [1], [True], [999999999988], [999999999990], [9999999968], [982451652], [999999999991], [999999999987], [982451651], [9999999969], [2], [1572868], [982451650], [3], [64], [-1], [1572870], [31], [1572871], [982451654], [9999999970], [32], [33], [74], [982451649], [30], [4], [65], [999999999986], [34], [72], [5], [73], [70], [25], [24], [6], [26], [-71], [999999999992], [1572872], [9999999971], [-70], [71], [27], [66], [999999999993], [9999999972], [999999999994], [17], [1572873], [-55], [63], [-72], [18], [29], [35], [67], [1572874], [982451648], [9999999965], [-56], [999999999995], [68], [61], [75], [23], [19], [8], [999999999985], [-69], [62], [60], [9999999973], [999999999996], [22], [-62], [37], [999999999984], [999999999983], [999999999982], [36], [28], [999999999997], [39], [-45], [69], [-16], [38], [-63], [9999999964], [-68], [-67], [-44], [16], [9], [59], [40]]
results = [True, True, False, False, True, True, True, True, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, True, False, False, False, True, True, False, False, False, False, False, False, False, False, False, False, False, False, True, True, False, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, True, False, False, False, False, False, True, False, True, False, False, False, False, False, False, True, False, True, True, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, False]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(prime_num(*inp), exp, 0)
