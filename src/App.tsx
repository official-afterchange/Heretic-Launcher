import { lazy, Suspense } from 'react';
import { BrowserRouter, Routes, Route } from 'react-router-dom';

import Layout from './layout';

const Home = lazy(() => import('./pages/home'));
const Info = lazy(() => import('./pages/info'));
const Browser = lazy(() => import('./pages/browser'));
const Account = lazy(() => import('./pages/account'));
const Settings = lazy(() => import('./pages/settings'));


function App() {
  return (
    <BrowserRouter>
      {/* Routes */}
      <Suspense fallback={null}>
        <Routes>
          <Route element={<Layout />}>
            <Route path="/" element={<Home />} />
            <Route path="/info" element={<Info />} />
            <Route path="/browser" element={<Browser />} />
            <Route path="/account" element={<Account />} />
            <Route path="/settings" element={<Settings />} />
          </Route>
        </Routes>
      </Suspense>
    </BrowserRouter>
  );
}

export default App;