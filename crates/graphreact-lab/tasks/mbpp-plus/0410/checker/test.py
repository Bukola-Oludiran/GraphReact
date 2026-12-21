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


inputs = [[['Python', 3, 2, 4, 5, 'version']], [['Python', 15, 20, 25]], [['Python', 30, 20, 40, 50, 'version']], [['Python', 10, 5, 2.5, 2.5, 'version']], [['Python', 'version', 'is', '3.8.5', 1, 2, 3, 4, 5]], [['Python', [10, 5, 2.5, 2.5], 15, [20, 25]]], [['Python', [10, 5, 2.5, 2.5], 'version', 15, [20, 25]]], [['Python', 10, 3, 2.5, 2.5, 'version']], [['Python', 5, 'version', 'is', '3.8.5', 1, 2, 3, 4, 5]], [['Python', 4, 10, 3, 2.5, 2.5, 'version']], [['Python', 10, 5, 2.5, 2.5, 'version', 'Python']], [['PythonPython', [10, 5, 2.5, 2.5], 25, [20, 25], 'PythonPython']], [['n', 'version', [10, 5, 2.5, 2.5], 'version', 15, [20, 25]]], [['PythonPython', [10, 5, 2.5, 2.5], 25, 'PythonPython']], [['Python', [10, 5, 2.5, 2.5], 'version', 15, [20, 25], [10, 5, 2.5, 2.5]]], [['PythonPython', [10, 5, 2.5, 2.5], 25, 'PythonPython', 'PythonPython']], [['Python', 5, 'version', 'is', '3.8.5', 1, 2, 3, 4, 5, 3]], [['PythonPython', [10, 5, 2.5, 2.5], 25, [20, 25], 'PythhonPython', 'PythonPython', 25]], [['PythonPython', [10, 5, 2.5, 2.5], 25, 3, [20, 25], 'PythhonPython', 'PythonPython', 25]], [['PythonPython', [10, 5, 2.5, 2.5], 25, [20, 25], 'PythhonPython', 'PythonPython', 25, 'PythhonPython', 25]], [['PythonPython', [10, 5, 2.5, 2.5], 25, [20, 25], 'PythhonPython', 'PythonPython', 25, 'PythhonPython', 25, 'PythonPython']], [['Python', [10, 5, 2.5, 2.5], 'version', 15, [20, 25], 'Python']], [['PythonPython', [10, 5, 2.5, 2.5, 2.5], 25, [20, 25], 'PythhonPython', [10, 5, 2.5, 2.5, 2.5], 'PythonPython', 25, 'PythhonPython', 25, 'PythonPython']], [['Python', 10, 5, 2.5, 2.5, 'version', 10]], [[[10, 5, 2.5, 2.5, 2.5, 2.5], [10, 5, 2.5, 2.5, 2.5, 2.5], 'Python', [10, 5, 2.5, 2.5, 2.5, 2.5], 15, [20, 25], [10, 5, 2.5, 2.5, 2.5, 2.5]]], [['Python', 'version', 'is', '3.8.5', 1, 2, 'PythhonPython', 3, 4, 5]], [['n', 'version', [10, 5, 2.5, 2.5], 15, [20, 25]]], [['Python', 'Py', [10, 5, 2.5, 2.5], 15, [20, 25]]], [[[10, 5, 2.5, 2.5], 25, 'PythonPython', 'PythonPython']], [[[10, 5, 2.5, 2.5, 5], [10, 5, 2.5, 2.5, 5], 25, 'version']], [['PythonPython', [10, 5, 2.5], 25, [20, 25], 'PythonPython']], [['Python', 'Py', 15, [20, 25]]], [['PythonPython', 'PythonPytthon', [10, 5, 2.5, 2.5], 'Py', 3, [20, 25], 'Pythh3.8.5onPython', 'PythonPython', 25, 'PythhonPython', 25]], [['Python', 'versioen', 'is', '3.8.5', 1, 2, 'Python', 'PythhonPython', 3, 4, 5]], [['Python', [10, 5, 2.5, 2.5], 'version', 'veirsion', 15, [20, 25], 'Python']], [['Python', [10, 5, 2.5, 2.5], 'version', 15, [5, 20, 25], 15, 15]], [['PythonPython', 25, [20, 25], 'PythhonPython', 'PythonPython', 25, 25]], [['n', [10, 5, 2.5], 'version', [10, 5, 2.5], 'version', 15, [20, 25]]], [['PythonPython', [10, 5, 2.5, 2.5], 25, [20, 25], 'PythhonPython', 'tPythonPython', 25]], [['Python', 'version', 'is', '3.8.5', 1, 2, 'PythhonPython', 3, 4, 5, '3.8.5']], [['PythonPython', [10, 5, 2.5, 2.5], 25, 3, [20, 25], 'PythhonPython', 'PythonPython', 25, [10, 5, 2.5, 2.5]]], [['Python', [10, 5, 2.5, 2.5], [19, 25], 15, [19, 25], 'Python', 'Python']], [['PythonPython', 25, [20, 25], 'PythhonPython', 24, 25, 25]], [[20, 'Python', 5, 'version', 'is', '3.8.5', 1, 2, 3, 4, 5, 3, 5]], [['Python', 'version', 'is', '3.8.5', 1, 2, 4, 5]], [['Python', 'version', 'is', '3.8.5', 1, 4, 2, 'PythhonPython', 3, 4, 5, 'Python']], [['n', [10, 5, 2.5], 'version', 'version', 25, [20, 25], [10, 5, 2.5]]], [['PythonPython', 25, [20, 25], 'PythhonPython', 'PythonPython', 25]], [['Python', 'version', 'is', '3.8.5', 1, 4, 2, 'PythhonPython', 3, 4, 5, 'Python', 2]], [[25, 'PythonPython', [10, 5, 2.5, 2.5], 25, 3, [20, 25], 'PythhonPython', 'PythonPython', 25]], [['n', [10, 5, 2.5], 'version', 'version', 25, [20, 25], 'PythonPytthon', [10, 5, 2.5]]], [['Python', 4, 'version', 'is', '3.8.5', 1, 2, 3, 4, 5, 3]], [['Python', [10, 5, 2.5, 2.5, 2.5], 3, [20, 25]]], [[[1, 20, 25], 'PythonPython', [10, 5, 2.5], 25, [1, 20, 25], 'PythonPython']], [['Python', 5, 'version', 'is', '3.8.5', 1, 2, 3, 4, 5, 3, 5, 5]], [['Python', 'version', 5, 'is', '3.8.5', 4, 3, 2, 'PythhonPython', 3, 4, 5, 'Python', 2, 4]], [[25, 'PythonPython', 'PythonPython']], [['Python', [10, 5, 2.5, 2.5], [19, 25], 15, [19, 25], 'Python', 'Python', [19, 25]]], [['Python', [10, 5, 2.5, 2.5], [25], 15, [25], 'Python', 'Python']], [['Python', 'Py', 15, 16, [20, 25]]], [['n', [10, 5, 2.5], 'version', 'version', 25, [20, 25], [10, 5, 2.5], 25]], [['version', [10, 5, 2.5, 2.5], 'version', 14, [20, 25, 25]]], [['Python', 'Py', [10, 5, 2.5, 2.5], 15, [20, 25], 15]], [['Python', 'PyPythonPytthon', 15, [20, 25]]], [['PythonPython', [10, 5, 2.5, 2.5], 25, 3, [20, 25], 'PythhonPython', 'Pythhon', 'PythonPython']], [['n', [10, 5, 2.5], 'version', 'version', 25, [20, 25], 'PythonPytthon', [10, 5, 2.5], [10, 5, 2.5]]], [['Python', 5, 5, 2.5, 2.5, 'version', 'Python']], [['Python', 'version', 'is', '3.8.5', 2, 'version', 'PythhonPython', 3, 4, 5]], [['PythonPython', [10, 5, 2.5, 2.5], 25, 3, [20, 25], 'PythhonPython', 'PythonPython', 25, 24, [10, 5, 2.5, 2.5]]], [[5, 'version', 'is', '3.8.5', 1, 2, 3, 4, 5, 3, 5, 5, 1]], [['Python', [10, 5, 2.5, 2.5, 2.5], 3, [20, 25], [20, 25], 'Python']], [['Python', 10, 5, 2.5, 2.5, 'version', 'Python', 2.5, 2.5]], [['Python', 'tPython', 10, 5, 2.5, 2.5, 'version', 'Python', 2.5]], [['PythonPython', 'PythonPytthon', [2.5, 10, 5, 2.5, 2.5], 'Py', 3, [2.5, 10, 5, 2.5, 2.5], [20, 25], 'Pythh3.8.5onPython', 'PythonPython', 25, 'PythhonPython', 25]], [['nn', [10, 5, 2.5], 'version', 'version', 25, [20, 25], [10, 5, 2.5], 25, 25]], [['versioen', [10, 5, 2.5, 2.5], 'n', 15, [20, 25], [10, 5, 2.5, 2.5]]], [['PythonPyothon', 'PythonPPythonPytthonython', [9, 5, 2.5, 2.5], 25, 'PythonPython']], [[[19, 25], 15, [19, 25], 'Python', 'Python', [19, 25], [19, 25]]], [['Python', 4, 'version', 'is', 1, 2, 3, 4, 5, 3, 5]], [['PythonPythoveirsionn', 'PythonPython', [10, 5, 2.5, 2.5, 2.5], 25, [20, 25], 'PythhonPython', [10, 5, 2.5, 2.5, 2.5], 'PythonPython', 25, 'PythhonPython', 25, 'PythonPython']], [['PythonPython', [10, 5, 2.5, 2.5], 25, [10, 5, 2.5, 2.5], [20, 25], 'PythhonPython', 'PythonPython', 25, 'PythhonPython', 25, 'PythonPython']], [['Python', 'versioen', 'is', '3.8.5', 'vertPythonPythonioen', 1, 2, 'Python', 'PythhonPythhonPythonPython', 3, 4, 5, '3.8.5']], [['Python', 5, 'version', 'is', '3.8.5', 1, 2, 3, 1, 4, 5, 3, 5, 5, 1]], [['version', 'versinon', [10, 5, 2.5, 2.5], 'version', 14, [20, 25, 25]]], [['Python', 5, 'version', 'is', '3.8.5', 1, 2, 3, 4, 3, 5, 5]], [['Python', [10, 5, 2.5, 2.5], [25], 15, [25], 'Python']], [['Python', 5, 'version', 'is', '3.8.5', 2, 1, 2, 3, 4, 5]], [['n', [10, 5, 2.5], 'version', 'version', 25, [20, 25], 'tPythonPython', 26, [10, 5, 2.5]]], [['versioen', [2.5, 10, 5, 2.5, 2.5], 'n', [2.5, 10, 5, 2.5, 2.5], 15, [20, 25], [2.5, 10, 5, 2.5, 2.5]]], [['Python', 'version', 5, 'is', '3.8.5', 4, 3, 2, 'PythhonPython', 3, 4, 5, 'Python', 2, 3]], [[25, 'PythonPython', 'PythonPython', 25]], [['vversion', 'Python', 'version', 'is', '3.8.5', 1, 4, 9, 'PythhonPython', 3, 4, 5, 'Python']], [['PythonPPythonPytthonython', 25, [20, 25], 'PythonPython']], [['Python', [25], 15, [25], 'Python', [10, 5, 2.5, 2.5], 'Python', 15]], [['PythonPython', [10, 5, 2.5, 2.5], 25, [20, 25, 25], 'PythhonPython', [20, 25, 25], 'PythonPython', 25]], [['Python', 4, 'version', '3.vversion8.5', '3.8.5', 1, 4, 2, 'PythhonPython', 3, 5, 'Python', 2]], [['PythonPython', 24, [10, 5, 2.5, 2.5], 25, 'PythonPython']], [[16, 'Python', [10, 5, 2.5, 2.5], 'vsion', 15, [5, 20, 25], 15, 15]], [['Python', 'version', 5, 'is', '3.8.5', 1, 2, 'PythhonPython', 3, 4, 5, '3.8.5']], [[[20, 25, 25], 'Python', 'Py', [10, 5, 2.5, 2.5], 15, [20, 25, 25], [20, 25, 25]]], [[[10, 5, 2.5, 2.5], 25, [20, 25], 'PythonPython', 25, 'PythhonPython', 25]], [['Python', [9, 20, 25], 'Py', [10, 5, 2.5, 2.5], 15, [9, 20, 25], 15]], [['nn', [10, 5, 2.5], 'version', 'verission', 25, [20, 25], [10, 5, 2.5], 25, 25]], [['Python', 5, 'version', 'is', '3.8.5', 1, 2, 3, 4, 3, 5, 5, '3.8.5']], [['verission', 'Python', 'version', 'is', '3.8.5', 1, 2, 3, 4, 5]], [['version', [10, 9, 5, 2.5, 2.5], 'version', 14, [20, 25, 25]]], [['Python', 'Py', 15, 16, [21, 20, 25]]]]
results = [2, 15, 20, 5, 1, 15, 15, 3, 1, 3, 5, 25, 15, 25, 15, 25, 1, 25, 3, 25, 25, 15, 25, 5, 15, 1, 15, 15, 25, 25, 25, 15, 3, 1, 15, 15, 25, 15, 25, 1, 3, 15, 24, 1, 1, 1, 25, 25, 1, 3, 25, 1, 3, 25, 1, 2, 25, 15, 15, 15, 25, 14, 15, 15, 3, 25, 5, 2, 3, 1, 3, 5, 5, 3, 25, 15, 25, 15, 1, 25, 25, 1, 1, 14, 1, 15, 1, 25, 15, 2, 25, 1, 25, 15, 25, 1, 24, 15, 1, 15, 25, 15, 25, 1, 1, 14, 15]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(min_val(*inp), exp, 0)
