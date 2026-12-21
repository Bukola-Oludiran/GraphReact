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


inputs = [[[5, 4, 7, 2, 1]], [[7, 2, 8, 1, 0, 5, 11]], [[1, 2, 3]], [[1, 3, 5, 7, 9, 2, 4, 6, 8, 10]], [[-3, -2, -1, 0, 1, 2, 3]], [[17, -12, 33, 4, -9, 0, 21, -7, 8, -5]], [[100, -200, 75, -50, 125, -250, 175, -40, 80, -60]], [[1, 2, 1, 3, 2, 1, 3, 4]], [[]], [[17, -98, 3, -2, -71, -250, -40, -250]], [[True, True, True, True, True, True, False, False]], [[17, -98, 3, -2, -71, -250]], [[-250, -2, -1, 0, 1, 2, 3]], [[-3, -2, -1, 0, 2, 3]], [[-3, -2, 80, -12, 2, 3]], [[-2, -2, 80, -12, 3, -2]], [[17, -98, 3, -2, -71, -40, -250, -40]], [[True, False, True, False, False, True, False, True, True]], [[1, 2, 1, 3, 2, 1, 1, 3, 4]], [[17, -98, 3, 18, -2, -71, -250]], [[1, 2, 1, 3, 2, 1, 3, 3, 3]], [[1, 2, 1, 2, 1, 1, 3, 5]], [[1, 2, 1, 3, 2, 1, 1, 3, 4, 3]], [[17, 33, 4, -9, 0, 21, -7, 8, -5]], [[1, 2, 1, 3, 21, 0, 1, 3, 3, 3]], [[1, 2, -40, 1, 3, 2, 1, 4]], [[1, 2, 1, 3, 2, 1, 3, 3, 3, 3]], [[1, 2, 1, 3, 2, 1, 3, 3, 3, 3, 2, 1]], [[1, 2, -40, 1, 3, 2, 1, 4, 2, 3]], [[1, 2, -40, 1, 3, 2, 1, -2]], [[17, 33, 4, -9, 0, 21, 75, 8, -5, -9, 17]], [[1, 2, -12, 1, 3, 2, 1, 4, 2, 3]], [[True, False, True, False, False, False, False, True, True, True]], [[1, 3, 5, 7, 9, 2, 2, 4, 6, 8, 10]], [[1, 2, 1, 3, 2, 1, 3, -12, 4, 1]], [[-3, -50, -1, 0, 2, 3]], [[17, -98, 3, -2, -71, -250, -40, -250, -250]], [[1, 2, 1, 3, 2, 1, 3, 3, 3, 3, 3]], [[-3, -2, 0, 2, 3]], [[-50, -2, 0, 2, 3, 2]], [[1, 2, 1, 3, 2, 1, 3, 4, 2]], [[17, -98, 3, 18, -2, -71, -250, 18]], [[-3, -2, 80, -12, 2, 2, 3]], [[-250, -2, -1, 5, 0, -71, 2, 3]], [[1, 2, 1, 3, 1, 1, 4]], [[100, -98, -50, 125, -250, 175, -40, 80, -60]], [[21, -98, 3, 18, -2, -71, -250, 18, 18]], [[17, -98, 3, 18, -2, -71, -250, -71]], [[True, False, True, False, False, True, True, False]], [[-3, -2, 80, -12, 2, 3, 3]], [[-71, -2, -1, 5, 0, -71, 2, 3]], [[-3, -2, 80, -12, -3, 2, 2, 3]], [[1, 2, 75, 1, 3, 2, 1, 3, 4, 2, 1]], [[17, -98, 3, 18, -2, -71, -250, -71, -2]], [[100, -98, -50, 125, -250, 175, -40, 80, -9, -60]], [[2, 2, 1, 3, 2, 1, 1, 3, 4]], [[1, 2, -40, 1, 3, 2, 1, 4, 3]], [[False, False, False, False]], [[True, False, False, False, False, True, True, False]], [[2, -40, 1, 3, 2, 1, -2]], [[-98, 3, -2, -71, -250, -250, -250]], [[5, -98, 3, -2, -71, -250]], [[-3, 4, -2, 0, 2, 3, 2]], [[-40, 1, 2, 1, 3, 2, 1, 3, 4]], [[17, -98, 3, -2, -71, -40, -250, -40, -71]], [[False, False, False]], [[1, 2, -40, 1, 3, 2, -2]], [[-3, -50, -1, 2, 3]], [[-3, -2, 80, -200, 3]], [[1, 2, 1, 3, 1, 3, 3, 3, 9]], [[1, 2, 3, 2, 1, 3, -12, 4]], [[1, 2, 1, 3, 3, 1, 3, 3, 3]], [[-3, 4, -2, 0, 175, 2, 3, 2, 2]], [[1, 2, 1, 3, 2, 33, 1, 3, 4, 3]], [[-250, -2, -60, 0, 1, 2, 3, -2]], [[-3, -2, -1, 0, 1, 1, 3]], [[100, -98, -50, 125, -250, 175, -40, 80, -9]], [[1, 2, -40, 1, 3, 2, 1, 4, 2, 3, 3]], [[-3, -2, -12, -5, -3, 2, 2, 3]], [[1, 2, 1, 3, 2, 1, 3, 4, 2, 4]], [[5, 1, 2, 1, 3, 2, 1, 1, 9, 3, 4]], [[17, -98, 3, -1, -71, -40, -250, -40, -71]], [[1, 2, 1, 2, 1, 3, 5, 3]], [[1, 2, -40, 1, 3, 2, 1, -41, 4, -3, 3]], [[-3, -2, -1, 0, 1, 2, 3, 0]], [[3, 5, 7, 9, 2, 2, -40, -71, 4, 6, 8, 10, 7]], [[100, -98, -50, 125, -250, 175, -40, 80, -9, -9, -250]], [[17, -98, 3, 18, -2, -71, -250, -71, 17]], [[2, -3, -2, 80, -12, -3, 2, 2, 3]], [[1, 2, 1, 17, 3, 2, 1, 1, 3, 4, 2]], [[-3, -2, -1, 0, 1, 3, 2, 3]], [[2, -40, 1, 3, 2, 4, 2, 3]], [[2, 2, 1, 3, 1, 1, 3, 4]], [[-3, -49, -1, 2, 3]], [[1, 2, 1, 3, 9, 2, 1, 3, 3, 3, 3, 3]], [[-3, -2, -12, -3, 2, 2, 3]], [[1, 2, 1, 3, 2, 1, 5, 3, -12, 4, 1]], [[True, False, True, True, False, False, True, True, False]], [[-3, -2, 80, -12, 2, 80, 3]], [[1, 1, 1, 2, 1, 1, 6, 3]], [[False, False, False, False, True, False]], [[-2, -3, -50, -1, 2, 3]], [[100, -98, -51, 125, 175, -40, 80, -9]], [[-3, 80, -12, 1, 80, 3]], [[17, 33, 4, -9, 0, 75, 8, -5, -9, 75]], [[-40, 0, 2, 1, 3, 2, 1, 4, 4]], [[1, 2, -12, 1, 3, 2, 1, 4, 33, 3]], [[17, -98, 6, -2, -71, -250, -40, -250]], [[17, 33, 4, 2, -9, 0, 75, 8, -5, -9, 75, -5]]]
results = [4, 9, 1, 20, 9, 21, 24, 13, 0, 13, 16, 6, 9, 6, 7, 10, 13, 16, 18, 9, 22, 16, 24, 18, 29, 12, 29, 39, 20, 12, 31, 20, 20, 25, 21, 6, 18, 37, 4, 10, 16, 13, 11, 12, 11, 22, 18, 12, 12, 9, 13, 13, 27, 16, 24, 16, 16, 6, 13, 9, 11, 6, 11, 16, 16, 3, 9, 4, 4, 28, 12, 28, 18, 24, 16, 11, 18, 25, 12, 20, 31, 16, 16, 27, 12, 36, 27, 16, 18, 27, 13, 13, 13, 6, 46, 9, 27, 16, 11, 16, 10, 6, 12, 6, 24, 18, 21, 16, 34]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(find_even_pair(*inp), exp, 0)
