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


inputs = [[[1, 2, 3, 3, 3, 3, 10], 7, 3], [[1, 1, 2, 4, 4, 4, 6, 6], 8, 4], [[1, 1, 1, 2, 2], 5, 1], [[], 0, 1], [[], 1, 0], [[], 1, 1], [[], 0, 0], [[], 0, -1], [[True], 1, 2], [[], 2, 0], [[], 2, -1], [[], 2, 2], [[], 1, 2], [[], 2, 1], [[], 0, 2], [[52], 2, 0], [[], 1, -1], [[52], 2, 2], [[], 3, 2], [[], 52, 2], [[], 53, 2], [[], 52, 1], [[], 52, 53], [[True], 2, 2], [[52], 3, 2], [[], 52, 52], [[], 53, 53], [[], 52, -1], [[], 3, 0], [[], 53, 3], [[], 52, 0], [[], 2, 53], [[52, 52], 3, 2], [[52, 52], 4, 2], [[52], 3, 0], [[], 4, 1], [[52, 52, 52], 52, 2], [[52, 52], 53, 53], [[52, 52, 52, 52], 52, 2], [[52, 52, 52], 53, 53], [[52], 2, 1], [[52, 52], 2, -1], [[], 52, 4], [[], 3, -1], [[52, 52], 52, 52], [[52], 53, 53], [[28.804254987535558], 3, 3], [[], 4, -1], [[], 3, 3], [[52, 52, 52], 52, 3], [[], 4, 4], [[53], 3, 3], [[], 4, 53], [[28.804254987535558], 53, 2], [[28.804254987535558], 4, 2], [[True], 52, 2], [[True], 53, 2], [[28.804254987535558], 4, 3], [[], 54, 53], [[25.39355163010451], 54, 3], [[True], 2, 1], [[], 2, 3], [[True], 2, 0], [[True], 54, 0], [[52, 52], 52, 53], [[52], 1, 4], [[], 54, -1], [[52, 52], 53, 2], [[53], 3, 2], [[], 54, 2], [[], 4, 2], [[25.39355163010451], 3, 3], [[], 3, 53], [[53], 4, 3], [[True], 2, 3], [[28.804254987535558, 28.804254987535558], 4, 3], [[True, True], 53, 52], [[], 53, 52], [[True, True], 4, 4], [[True, True], 3, 4], [[52], 1, 2], [[False, False, True], 52, 52], [[28.804254987535558, 28.804254987535558], 2, 4], [[52, 52, 52, 52], 52, 1], [[51, 52, 52], 52, 53], [[28.804254987535558], 5, 2], [[52, 52, 52, 52], 52, 0], [[], 3, 4], [[True], 52, 53], [[True, True, True], 53, 2], [[True, True, True], 4, 4], [[True, True], 54, 0], [[52, 52, 52], 51, 51], [[28.804254987535558, 28.804254987535558], 53, 2], [[True], 2, 4], [[23.860250214479723], 52, 2], [[28.804254987535558], 5, 1], [[True], 54, 4], [[52], 3, 3], [[28.804254987535558], 5, 3], [[28.804254987535558, 28.804254987535558], 53, 53], [[52, 52], 53, 54], [[52, 52], 52, 54], [[52], 4, 3]]
results = [True, False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(is_majority(*inp), exp, 0)
