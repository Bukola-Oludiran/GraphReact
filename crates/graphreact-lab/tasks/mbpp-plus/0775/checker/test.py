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


inputs = [[[2, 1, 4, 3, 6, 7, 6, 3]], [[4, 1, 2]], [[1, 2, 3]], [[2, 5, 4, 3, 6, 7, 8, 9]], [[1, 3, 5, 7, 9, 11, 13, 15]], [[2, 13, 5, 4, 3, 6, 7, 8, 9]], [[1, 3, 5, 7, 15, 9, 11, 13, 15]], [[2, 5, 4, 3, 6, 7, 8]], [[2, 13, 5, 4, 4, 3, 6, 7, 8, 13]], [[2, 5, 4, 3, 3, 6, 8, 8, 8, 9]], [[2, 13, 5, 15, 4, 11, 3, 6, 7, 8, 9]], [[2, 9, 5, 4, 4, 3, 6, 13, 7, 8, 13]], [[1, 3, 5, 7, 15, 9, 11, 13, 15, 3]], [[2, 5, 4, 3, 7, 8, 9, 5]], [[2, 9, 5, 4, 5, 3, 6, 13, 7, 8, 13]], [[1, 3, 5, 7, 15, 9, 11, 13, 15, 3, 3]], [[2, 13, 5, 15, 4, 7, 11, 3, 6, 7, 8, 9]], [[2, 13, 5, 15, 4, 4, 11, 3, 6, 7, 8, 9]], [[2, 5, 4, 3, 7, 8]], [[2, 13, 5, 15, 7, 11, 3, 6, 7, 8, 9, 3]], [[2, 13, 5, 15, 4, 4, 11, 3, 6, 7, 8, 9, 5]], [[2, 13, 5, 15, 4, 11, 3, 6, 7, 8, 9, 5]], [[3, 9, 5, 4, 4, 3, 3, 6, 13, 7, 8, 13]], [[2, 5, 4, 3, 6, 8, 9, 7]], [[1, 5, 6, 15, 9, 11, 13, 15, 3]], [[3, 5, 7, 15, 9, 11, 13, 15, 3]], [[1, 3, 5, 7, 15, 9, 13, 11, 13, 15]], [[3, 9, 5, 4, 4, 3, 3, 6, 13, 7, 8, 3]], [[1, 5, 6, 15, 9, 11, 13, 15, 8]], [[1, 5, 4, 3, 3, 6, 8, 8, 8, 9]], [[2, 13, 5, 15, 4, 4, 11, 3, 11, 6, 7, 8, 9, 5]], [[3, 13, 5, 15, 4, 4, 11, 3, 6, 7, 8, 9, 9]], [[3, 13, 5, 15, 4, 4, 11, 3, 6, 8, 8, 9, 9]], [[1, 3, 3, 5, 7, 15, 11, 9, 11, 13, 15]], [[2, 9, 5, 7, 4, 3, 6, 13, 7, 8, 13]], [[2, 13, 5, 4, 4, 3, 1, 7, 8, 13]], [[1, 5, 4, 3, 3, 6, 8, 8, 8]], [[2, 5, 15, 4, 7, 11, 3, 6, 7, 8, 9]], [[2, 9, 5, 5, 4, 3, 6, 13, 7, 8, 13]], [[1, 5, 4, 3, 3, 6, 3, 10, 8, 8, 8, 9]], [[1, 5, 4, 3, 3, 6, 8, 8, 11, 8, 9]], [[3, 13, 5, 15, 4, 11, 3, 6, 7, 8, 9, 9]], [[2, 13, 15, 4, 7, 11, 3, 6, 7, 8, 9]], [[1, 3, 3, 5, 7, 7, 15, 11, 9, 11, 13, 15, 5]], [[1, 5, 4, 3, 6, 8, 9, 7]], [[1, 3, 5, 7, 15, 9, 11, 4, 13, 15, 3, 3]], [[2, 9, 5, 4, 4, 6, 13, 7, 8, 13]], [[3, 9, 5, 7, 4, 3, 3, 6, 13, 7, 8, 13, 3]], [[3, 9, 2, 5, 4, 6, 4, 3, 3, 6, 13, 7, 8, 3]], [[1, 3, 7, 9, 11, 15]], [[1, 5, 4, 3, 3, 8, 8, 8, 9, 8, 4]], [[1, 3, 5, 5, 7, 9, 11, 13, 15]], [[2, 13, 5, 15, 15, 11, 3, 6, 7, 8, 9, 3]], [[1, 3, 3, 5, 7, 7, 15, 11, 9, 11, 13, 15, 9, 5]], [[1, 5, 6, 15, 9, 11, 7, 13, 15, 8]], [[2, 13, 5, 15, 4, 4, 11, 3, 6, 7, 8, 9, 5, 3]], [[1, 5, 6, 9, 11, 7, 13, 15, 8, 15]], [[1, 5, 4, 3, 3, 6, 8, 8, 11, 8, 9, 3]], [[13, 5, 15, 4, 4, 11, 3, 11, 6, 7, 8, 9, 5]], [[10, 1, 5, 6, 9, 11, 7, 13, 15, 8, 15]], [[3, 5, 7, 15, 9, 11, 13, 15, 3, 3]], [[2, 13, 5, 4, 3, 6, 3, 7, 8, 5, 5]], [[1, 3, 7, 9, 11, 15, 3]], [[3, 9, 4, 4, 3, 3, 6, 13, 7, 8, 13, 4]], [[2, 9, 5, 4, 5, 3, 6, 12, 13, 7, 8, 13, 2]], [[3, 5, 7, 15, 9, 11, 13, 15, 3, 13]], [[1, 5, 4, 3, 6, 8, 8, 8]], [[1, 3, 5, 7, 15, 9, 11, 4, 15, 3, 3]], [[3, 9, 5, 7, 4, 3, 3, 6, 13, 7, 8, 13, 3, 3]], [[1, 3, 5, 7, 15, 9, 13, 11, 12, 13, 15]], [[2, 13, 5, 15, 4, 4, 10, 3, 6, 7, 8, 9]], [[1, 5, 6, 15, 9, 11, 13, 10, 3]], [[3, 5, 7, 15, 9, 13, 11, 13, 15, 15]], [[1, 5, 15, 9, 11, 13, 10, 3]], [[2, 5, 4, 3, 7, 8, 5, 5]], [[15, 1, 3, 5, 15, 15, 9, 11, 16, 11, 13, 15]], [[1, 5, 4, 3, 3, 6, 8, 8, 8, 8]], [[1, 3, 5, 7, 15, 9, 11, 13, 15, 3, 15]], [[1, 3, 5, 7, 9, 11, 13, 15, 3, 3]], [[1, 5, 6, 9, 11, 13, 10, 3]], [[1, 5, 4, 3, 2, 3, 6, 3, 10, 8, 8, 8, 9]], [[2, 9, 5, 5, 5, 3, 6, 12, 13, 9, 8, 13, 2]], [[3, 9, 5, 7, 4, 3, 3, 6, 13, 2, 8, 13, 3, 2]], [[2, 5, 2, 3, 3, 6, 8, 8, 8, 9]], [[1, 5, 6, 15, 9, 11, 13, 15, 8, 15]], [[2, 4, 3, 7, 8, 10, 5]], [[2, 13, 13, 5, 4, 3, 6, 7, 8, 9, 7]], [[3, 5, 7, 15, 9, 13, 11, 13, 15]], [[2, 5, 4, 3, 3, 8, 6, 8, 8, 8, 9]], [[1, 15, 5, 6, 15, 9, 11, 13, 15, 8, 15]], [[2, 9, 5, 5, 4, 3, 6, 13, 7, 8, 13, 8, 2]], [[2, 13, 13, 5, 4, 6, 7, 8, 9, 7]], [[1, 5, 4, 11, 3, 6, 8]], [[1, 5, 15, 9, 11, 13, 15, 8, 15]], [[2, 13, 5, 15, 7, 11, 3, 6, 7, 8, 9]], [[10, 1, 5, 6, 9, 11, 7, 13, 15, 8, 7, 15]], [[3, 9, 3, 5, 7, 4, 3, 6, 13, 7, 8, 13, 3, 3]], [[1, 15, 11, 5, 6, 15, 9, 11, 13, 15, 8, 15]], [[2, 5, 4, 3, 7, 8, 9, 5, 5, 5]], [[1, 5, 6, 15, 9, 11, 7, 15, 8]], [[1, 5, 6, 9, 11, 7, 15, 7, 15]], [[3, 9, 5, 7, 4, 3, 3, 6, 13, 7, 8, 13, 3, 5]], [[7, 13, 5, 15, 15, 11, 3, 6, 7, 8, 9, 3]], [[1, 3, 5, 5, 7, 1, 11, 13, 15]], [[2, 13, 5, 15, 4, 11, 6, 7, 8, 9, 11, 4]]]
results = [True, True, False, True, True, False, True, True, False, False, False, False, True, False, False, True, True, False, False, False, False, False, False, False, True, True, True, False, True, False, False, False, False, True, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, True, False, True, False, True, False, False, True, False, False, False, True, False, True, False, False, True, False, False, False, True, False, False, True, True, False, True, False, True, True, True, False, False, False, False, True, False, True, True, False, False, False, False, False, False, False, False, False, True, False, True, True, False, False, True, False]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(odd_position(*inp), exp, 0)
